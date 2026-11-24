//! VPK v2 single-file writer (embedded/inline data, `ArchiveIndex = 0x7FFF`).
//!
//! Implements the Source 2 VPK **version 2** layout. Note that the v2 header is
//! 28 bytes (7 × u32), *not* the 12-byte v1 header — v2 appends four section
//! sizes after `TreeSize`. Writing a 12-byte header with `Version = 2` would
//! make the client read the section sizes out of the tree and reject the pak.
//!
//! ```text
//! ┌────────────────────────────────────────────────────────────────┐
//! │ Header (28 bytes, 7 × u32, little-endian)                     │
//! │   0x00 Signature             = 0x55AA1234                     │
//! │   0x04 Version               = 2                               │
//! │   0x08 TreeSize              = bytes of the directory tree    │
//! │   0x0C FileDataSectionSize   = bytes of inline file data      │
//! │   0x10 ArchiveMD5SectionSize = bytes of the archive hash sect │
//! │   0x14 OtherMD5SectionSize   = 48 (three 16-byte MD5s)        │
//! │   0x18 SignatureSectionSize  = 0 (unsigned, like workshop pk) │
//! ├────────────────────────────────────────────────────────────────┤
//! │ Directory tree  (TreeSize bytes)                              │
//! ├────────────────────────────────────────────────────────────────┤
//! │ File data section (FileDataSectionSize bytes)                 │
//! │   — every inline file's contents, concatenated in add order   │
//! ├────────────────────────────────────────────────────────────────┤
//! │ Archive hash section (ArchiveMD5SectionSize bytes)            │
//! │   — 28-byte records: u32 archiveIndex, u32 offset,            │
//! │     u32 length, [u8; 16] checksum                             │
//! ├────────────────────────────────────────────────────────────────┤
//! │ Other MD5 section (48 bytes)                                  │
//! │   — MD5(tree) | MD5(archive hashes) | MD5(everything prior)   │
//! ├────────────────────────────────────────────────────────────────┤
//! │ Signature section (0 bytes)                                   │
//! └────────────────────────────────────────────────────────────────┘
//! ```
//!
//! The directory tree is three nested levels of null-terminated strings, each
//! level terminated by an *empty* string: extension → directory → file name.
//! Each file name is followed by a 28-byte entry plus a `0xFFFF` u16 terminator.
//!
//! For inline entries (`ArchiveIndex = 0x7FFF`) the `EntryOffset` is measured
//! from the start of the file data section, so the absolute position is
//! `headerSize(28) + treeSize + entryOffset`.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;

use md5::{Digest, Md5};

use crate::error::{AppError, AppResult};

/// VPK magic number (both versions).
const VPK_SIGNATURE: u32 = 0x55AA1234;
const VPK_VERSION: u32 = 2;

/// Sentinel archive index meaning "data is inline in this directory file".
const ARCHIVE_INDEX_DIR: u16 = 0x7FFF;
/// File-entry list terminator.
const FILE_ENTRY_TERMINATOR: u16 = 0xFFFF;

/// Archive hash records cover 1 MiB chunks.
const ARCHIVE_HASH_CHUNK: u32 = 0x100000;
/// Fixed size of the "other MD5" section (three 16-byte hashes).
const OTHER_MD5_SECTION_SIZE: u32 = 48;
/// Size of one archive hash record (u16 + u16 + u32 + u32 + 16).
const ARCHIVE_HASH_RECORD_SIZE: usize = 28;

/// A single file staged for packing.
struct Entry {
    /// Canonical internal path, e.g. `videos/custom_bg.webm`.
    path: String,
    /// Directory level (lower-cased, `/` separators; `" "` when at root).
    dir: String,
    /// Base name without extension.
    name: String,
    /// Extension without the leading dot (`" "` when there is none).
    ext: String,
    data: Vec<u8>,
    /// CRC32 of `data`.
    crc: u32,
    /// Byte offset of `data` within the file data section.
    offset: u32,
    /// Length of `data`.
    len: u32,
}

/// Little-endian byte writer shared across the Source 2 layer.
struct ByteWriter {
    buf: Vec<u8>,
}

impl ByteWriter {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(4096),
        }
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    /// Write a null-terminated UTF-8 string.
    fn str(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(0u8);
    }

    fn into_vec(self) -> Vec<u8> {
        self.buf
    }
}

fn md5_bytes(data: &[u8]) -> [u8; 16] {
    let mut hasher = Md5::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest);
    out
}

/// Split a VPK internal path into its three tree levels.
///
/// VPK stores the path as `directory + "/" + name + "." + extension`, with the
/// three parts nested in the tree. An empty directory or extension is encoded
/// as a single space (`" "`) because an empty string terminates that level.
fn split_path(path: &str) -> AppResult<(String, String, String)> {
    let mut path = path.trim().trim_start_matches('/').to_string();
    if path.is_empty() {
        return Err(AppError::Invalid("VPK file path must not be empty".into()));
    }
    if path.as_bytes().contains(&0u8) {
        return Err(AppError::Invalid(format!(
            "VPK file path contains a NUL byte: {path:?}"
        )));
    }
    // Normalize Windows separators.
    path = path.replace('\\', "/");

    let (dir, file) = match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path.as_str()),
    };
    if file.is_empty() {
        return Err(AppError::Invalid(format!(
            "VPK file path has an empty filename: {path:?}"
        )));
    }

    let (name, ext) = match file.rfind('.') {
        Some(i) => (&file[..i], &file[i + 1..]),
        None => (file, ""),
    };
    if name.is_empty() {
        return Err(AppError::Invalid(format!(
            "VPK file path has an empty base name: {path:?}"
        )));
    }

    // Directory names are always lower-cased and `/`-separated per the spec.
    // An empty directory/extension level is encoded as a single space so it
    // doesn't collide with the empty-string level terminator.
    let dir = dir.to_lowercase();
    let dir = if dir.is_empty() { " ".to_string() } else { dir };
    let ext = if ext.is_empty() { " ".to_string() } else { ext.to_string() };

    Ok((dir, name.to_string(), ext))
}

fn canonical_path(dir: &str, name: &str, ext: &str) -> String {
    // `dir`/`ext` arrive with the VPK single-space sentinel for empty levels;
    // map it back so the canonical path has no spurious spaces.
    let dir = if dir == " " { "" } else { dir };
    let ext = if ext == " " { "" } else { ext };
    let mut s = String::new();
    if !dir.is_empty() {
        s.push_str(dir);
        s.push('/');
    }
    s.push_str(name);
    if !ext.is_empty() {
        s.push('.');
        s.push_str(ext);
    }
    s
}

/// Builds the archive hash section: one 28-byte record per 1 MiB of the file
/// data section, hashing the directory archive's own inline data (`0x7FFF`).
fn build_archive_hashes(file_data: &[u8]) -> Vec<u8> {
    // Each record is 28 bytes: `u32 archiveIndex, u32 startingOffset,
    // u32 count, [u8; 16] MD5` — the layout used by ValveResourceFormat's
    // VPK v2 reader. (No separate "hash type" field exists in the spec.)
    let mut out = ByteWriter::new();
    let total = file_data.len() as u64;
    let mut offset = 0u32;
    while (offset as u64) < total {
        let remaining = (total - offset as u64) as u32;
        let len = remaining.min(ARCHIVE_HASH_CHUNK);
        let chunk = &file_data[offset as usize..(offset as usize + len as usize)];
        out.u32(ARCHIVE_INDEX_DIR as u32);
        out.u32(offset);
        out.u32(len);
        out.bytes(&md5_bytes(chunk));
        offset += len;
    }
    out.into_vec()
}

/// Builds the 48-byte "other MD5" section.
///
/// Field order (per the wiki): MD5 of the tree, MD5 of the archive hash
/// section, MD5 of everything in the file up to this point.
fn build_other_md5(header: &[u8], tree: &[u8], file_data: &[u8], archive_hashes: &[u8]) -> [u8; 48] {
    let mut out = [0u8; 48];
    out[0..16].copy_from_slice(&md5_bytes(tree));
    out[16..32].copy_from_slice(&md5_bytes(archive_hashes));

    let mut whole = Vec::with_capacity(header.len() + tree.len() + file_data.len() + archive_hashes.len());
    whole.extend_from_slice(header);
    whole.extend_from_slice(tree);
    whole.extend_from_slice(file_data);
    whole.extend_from_slice(archive_hashes);
    out[32..48].copy_from_slice(&md5_bytes(&whole));
    out
}

fn build_header(tree_size: u32, file_data_size: u32, archive_hash_size: u32) -> Vec<u8> {
    let mut w = ByteWriter::new();
    w.u32(VPK_SIGNATURE);
    w.u32(VPK_VERSION);
    w.u32(tree_size);
    w.u32(file_data_size);
    w.u32(archive_hash_size);
    w.u32(OTHER_MD5_SECTION_SIZE);
    w.u32(0); // SignatureSectionSize: unsigned (workshop-item style)
    w.into_vec()
}

/// Accumulates files and writes them out as a single-file VPK v2.
#[derive(Default)]
pub struct VpkWriter {
    entries: Vec<Entry>,
    seen: HashSet<String>,
    next_offset: u64,
}

impl VpkWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage a file under an internal VPK path (e.g. `videos/custom_bg.webm`).
    ///
    /// `EntryOffset` and the file data section layout are assigned in the order
    /// files are added; the tree itself is emitted sorted by extension/dir/name.
    pub fn add_file(&mut self, path: &str, data: Vec<u8>) -> AppResult<()> {
        let (dir, name, ext) = split_path(path)?;
        let canonical = canonical_path(&dir, &name, &ext);

        if !self.seen.insert(canonical.clone()) {
            return Err(AppError::Invalid(format!(
                "duplicate VPK path: {canonical}"
            )));
        }

        if data.len() > u32::MAX as usize {
            return Err(AppError::Invalid(format!(
                "file too large for VPK (>4 GiB): {canonical}"
            )));
        }
        let len = data.len() as u32;
        let offset = u32::try_from(self.next_offset).map_err(|_| {
            AppError::Invalid("VPK file data section exceeds 4 GiB".into())
        })?;
        let new_end = self.next_offset + len as u64;
        if new_end > u32::MAX as u64 {
            return Err(AppError::Invalid(
                "VPK file data section exceeds 4 GiB".into(),
            ));
        }
        self.next_offset = new_end;

        let crc = crc32fast::hash(&data);

        self.entries.push(Entry {
            path: canonical,
            dir,
            name,
            ext,
            data,
            crc,
            offset,
            len,
        });
        Ok(())
    }

    /// The internal paths packed so far, in add order.
    pub fn entries(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.path.clone()).collect()
    }

    /// Serialize the directory tree.
    fn build_tree(&self) -> Vec<u8> {
        // extension -> directory -> filename -> entry index (sorted at every level).
        let mut by_ext: BTreeMap<String, BTreeMap<String, BTreeMap<String, usize>>> =
            BTreeMap::new();
        for (idx, e) in self.entries.iter().enumerate() {
            by_ext
                .entry(e.ext.clone())
                .or_default()
                .entry(e.dir.clone())
                .or_default()
                .insert(e.name.clone(), idx);
        }

        let mut w = ByteWriter::new();
        for (ext, dirs) in &by_ext {
            w.str(ext);
            for (dir, files) in dirs {
                w.str(dir);
                for (name, &idx) in files {
                    let e = &self.entries[idx];
                    w.str(name);
                    w.u32(e.crc);
                    w.u16(0); // preload bytes
                    w.u16(ARCHIVE_INDEX_DIR);
                    w.u32(e.offset);
                    w.u32(e.len);
                    w.u16(FILE_ENTRY_TERMINATOR);
                }
                w.str(""); // empty file name terminates the file list
            }
            w.str(""); // empty directory terminates the directory list
        }
        w.str(""); // empty extension terminates the tree
        w.into_vec()
    }

    /// Write the complete VPK v2 stream.
    pub fn write_to<W: Write>(&self, w: &mut W) -> AppResult<()> {
        let tree = self.build_tree();
        let tree_size = u32::try_from(tree.len())
            .map_err(|_| AppError::Invalid("VPK tree exceeds 4 GiB".into()))?;

        let mut file_data = Vec::with_capacity(self.next_offset as usize);
        for e in &self.entries {
            file_data.extend_from_slice(&e.data);
        }
        let file_data_size = u32::try_from(file_data.len())
            .map_err(|_| AppError::Invalid("VPK file data section exceeds 4 GiB".into()))?;

        let archive_hashes = build_archive_hashes(&file_data);
        let archive_hash_size = u32::try_from(archive_hashes.len())
            .map_err(|_| AppError::Invalid("VPK archive hash section exceeds 4 GiB".into()))?;

        let header = build_header(tree_size, file_data_size, archive_hash_size);
        let other_md5 = build_other_md5(&header, &tree, &file_data, &archive_hashes);

        w.write_all(&header)?;
        w.write_all(&tree)?;
        w.write_all(&file_data)?;
        w.write_all(&archive_hashes)?;
        w.write_all(&other_md5)?;
        w.flush()?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// VPK reader + merger (used to add the background to an existing language VPK)
// ---------------------------------------------------------------------------

/// One parsed directory-tree entry. Original entries keep their archive
/// index/offset/length (so external voice chunks stay referenced); entries we
/// add use inline data (`ARCHIVE_INDEX_DIR`).
#[derive(Debug, Clone)]
struct TreeEntry {
    dir: String,
    name: String,
    ext: String,
    crc: u32,
    preload: Vec<u8>,
    archive_index: u16,
    offset: u32,
    len: u32,
}

struct VpkArchive {
    entries: Vec<TreeEntry>,
    file_data: Vec<u8>,
    archive_hashes: Vec<u8>,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> AppResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| AppError::Invalid("VPK parse overflow".into()))?;
        if end > self.data.len() {
            return Err(AppError::Invalid("unexpected end of VPK data".into()));
        }
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u16(&mut self) -> AppResult<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> AppResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn cstr(&mut self) -> AppResult<String> {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos] != 0 {
            self.pos += 1;
        }
        if self.pos >= self.data.len() {
            return Err(AppError::Invalid("unterminated VPK string".into()));
        }
        let s = String::from_utf8_lossy(&self.data[start..self.pos]).into_owned();
        self.pos += 1;
        Ok(s)
    }
}

fn parse_tree(tree: &[u8]) -> AppResult<Vec<TreeEntry>> {
    let mut c = Cursor::new(tree);
    let mut entries = Vec::new();
    let mut ext = c.cstr()?;
    while !ext.is_empty() {
        let mut dir = c.cstr()?;
        while !dir.is_empty() {
            let mut name = c.cstr()?;
            while !name.is_empty() {
                let crc = c.u32()?;
                let preload_len = c.u16()? as usize;
                let archive_index = c.u16()?;
                let offset = c.u32()?;
                let len = c.u32()?;
                let preload = c.take(preload_len)?.to_vec();
                let term = c.u16()?;
                if term != FILE_ENTRY_TERMINATOR {
                    return Err(AppError::Invalid(
                        "bad VPK file-entry terminator".into(),
                    ));
                }
                entries.push(TreeEntry {
                    dir: dir.clone(),
                    name,
                    ext: ext.clone(),
                    crc,
                    preload,
                    archive_index,
                    offset,
                    len,
                });
                name = c.cstr()?;
            }
            dir = c.cstr()?;
        }
        ext = c.cstr()?;
    }
    Ok(entries)
}

fn parse_vpk(data: &[u8]) -> AppResult<VpkArchive> {
    if data.len() < 28 {
        return Err(AppError::Invalid("VPK file is too small".into()));
    }
    let mut h = Cursor::new(data);
    let signature = h.u32()?;
    let version = h.u32()?;
    if signature != VPK_SIGNATURE || version != VPK_VERSION {
        return Err(AppError::Invalid(format!(
            "unsupported VPK header (signature {signature:#x}, version {version})"
        )));
    }
    let tree_size = h.u32()? as usize;
    let file_data_size = h.u32()? as usize;
    let archive_md5_size = h.u32()? as usize;
    let tree_start = 28usize;
    let tree_end = tree_start
        .checked_add(tree_size)
        .ok_or_else(|| AppError::Invalid("VPK tree size overflow".into()))?;
    let file_start = tree_end;
    let file_end = file_start
        .checked_add(file_data_size)
        .ok_or_else(|| AppError::Invalid("VPK file data size overflow".into()))?;
    let md5_end = file_end
        .checked_add(archive_md5_size)
        .ok_or_else(|| AppError::Invalid("VPK MD5 section size overflow".into()))?;
    if md5_end > data.len() {
        return Err(AppError::Invalid("VPK sections exceed file size".into()));
    }
    Ok(VpkArchive {
        entries: parse_tree(&data[tree_start..tree_end])?,
        file_data: data[file_start..file_end].to_vec(),
        archive_hashes: data[file_end..md5_end].to_vec(),
    })
}

/// Extract every inline (`ArchiveIndex = 0x7FFF`) file from a VPK. Used to read
/// back the VPK produced by [`VpkWriter`] before merging it into a game archive.
pub fn inline_files(data: &[u8]) -> AppResult<Vec<(String, Vec<u8>)>> {
    let archive = parse_vpk(data)?;
    let mut out = Vec::new();
    for e in &archive.entries {
        if e.archive_index != ARCHIVE_INDEX_DIR {
            continue;
        }
        let start = e.offset as usize;
        let end = start
            .checked_add(e.len as usize)
            .ok_or_else(|| AppError::Invalid("VPK entry range overflow".into()))?;
        if end > archive.file_data.len() {
            return Err(AppError::Invalid("VPK entry points past file data".into()));
        }
        out.push((
            canonical_path(&e.dir, &e.name, &e.ext),
            archive.file_data[start..end].to_vec(),
        ));
    }
    Ok(out)
}

fn build_tree_from_entries(entries: &[TreeEntry]) -> Vec<u8> {
    let mut by_ext: BTreeMap<String, BTreeMap<String, BTreeMap<String, usize>>> = BTreeMap::new();
    for (idx, e) in entries.iter().enumerate() {
        by_ext
            .entry(e.ext.clone())
            .or_default()
            .entry(e.dir.clone())
            .or_default()
            .insert(e.name.clone(), idx);
    }
    let mut w = ByteWriter::new();
    for (ext, dirs) in &by_ext {
        w.str(ext);
        for (dir, names) in dirs {
            w.str(dir);
            for (name, &idx) in names {
                let e = &entries[idx];
                w.str(name);
                w.u32(e.crc);
                w.u16(e.preload.len() as u16);
                w.u16(e.archive_index);
                w.u32(e.offset);
                w.u32(e.len);
                w.bytes(&e.preload);
                w.u16(FILE_ENTRY_TERMINATOR);
            }
            w.str("");
        }
        w.str("");
    }
    w.str("");
    w.into_vec()
}

/// Add/override files in an existing VPK without touching its external chunk
/// archives. Original tree entries (voice/localization, pointing at
/// `pak01_000.vpk` etc.) are preserved; new entries are appended as inline data.
pub fn merge_vpk(original: &[u8], overrides: &[(String, Vec<u8>)]) -> AppResult<Vec<u8>> {
    let mut archive = parse_vpk(original)?;

    // canonical path -> (dir, name, ext, crc, data)
    let mut added: BTreeMap<String, (String, String, String, u32, Vec<u8>)> = BTreeMap::new();
    for (path, data) in overrides {
        let (dir, name, ext) = split_path(path)?;
        let canonical = canonical_path(&dir, &name, &ext);
        let crc = crc32fast::hash(data);
        added.insert(canonical, (dir, name, ext, crc, data.clone()));
    }

    archive.entries.retain(|e| {
        let canonical = canonical_path(&e.dir, &e.name, &e.ext);
        !added.contains_key(&canonical)
    });

    let mut file_data = archive.file_data;
    for (_, (dir, name, ext, crc, data)) in added {
        if data.len() > u32::MAX as usize {
            return Err(AppError::Invalid("VPK override file is too large".into()));
        }
        let offset = u32::try_from(file_data.len())
            .map_err(|_| AppError::Invalid("VPK inline data exceeds 4 GiB".into()))?;
        let len = data.len() as u32;
        file_data.extend_from_slice(&data);
        archive.entries.push(TreeEntry {
            dir,
            name,
            ext,
            crc,
            preload: Vec::new(),
            archive_index: ARCHIVE_INDEX_DIR,
            offset,
            len,
        });
    }

    let tree = build_tree_from_entries(&archive.entries);
    let tree_size = u32::try_from(tree.len())
        .map_err(|_| AppError::Invalid("VPK tree exceeds 4 GiB".into()))?;
    let file_data_size = u32::try_from(file_data.len())
        .map_err(|_| AppError::Invalid("VPK file data exceeds 4 GiB".into()))?;

    // Keep the external-archive hash records; rebuild the inline one.
    let mut archive_hashes = Vec::new();
    for rec in archive.archive_hashes.chunks_exact(ARCHIVE_HASH_RECORD_SIZE) {
        let index = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        if index != ARCHIVE_INDEX_DIR as u32 {
            archive_hashes.extend_from_slice(rec);
        }
    }
    archive_hashes.extend_from_slice(&build_archive_hashes(&file_data));

    let archive_hash_size = u32::try_from(archive_hashes.len())
        .map_err(|_| AppError::Invalid("VPK archive hash section exceeds 4 GiB".into()))?;
    let header = build_header(tree_size, file_data_size, archive_hash_size);
    let other_md5 = build_other_md5(&header, &tree, &file_data, &archive_hashes);

    let mut out = Vec::with_capacity(
        28 + tree.len() + file_data.len() + archive_hashes.len() + other_md5.len(),
    );
    out.extend_from_slice(&header);
    out.extend_from_slice(&tree);
    out.extend_from_slice(&file_data);
    out.extend_from_slice(&archive_hashes);
    out.extend_from_slice(&other_md5);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_path_normal() {
        let (dir, name, ext) = split_path("videos/custom_bg.webm").unwrap();
        assert_eq!(dir, "videos");
        assert_eq!(name, "custom_bg");
        assert_eq!(ext, "webm");
    }

    #[test]
    fn split_path_multi_ext() {
        let (dir, name, ext) = split_path("panorama/layout/dashboard_background.vxml_c").unwrap();
        assert_eq!(dir, "panorama/layout");
        assert_eq!(name, "dashboard_background");
        assert_eq!(ext, "vxml_c");
    }

    #[test]
    fn split_path_root_uses_space() {
        let (dir, name, ext) = split_path("readme.txt").unwrap();
        assert_eq!(dir, " ");
        assert_eq!(name, "readme");
        assert_eq!(ext, "txt");
    }

    #[test]
    fn header_is_28_bytes() {
        let h = build_header(10, 20, 30);
        assert_eq!(h.len(), 28);
        assert_eq!(u32::from_le_bytes([h[0], h[1], h[2], h[3]]), VPK_SIGNATURE);
        assert_eq!(u32::from_le_bytes([h[4], h[5], h[6], h[7]]), VPK_VERSION);
        assert_eq!(u32::from_le_bytes([h[8], h[9], h[10], h[11]]), 10);
        assert_eq!(u32::from_le_bytes([h[12], h[13], h[14], h[15]]), 20);
        assert_eq!(u32::from_le_bytes([h[16], h[17], h[18], h[19]]), 30);
        assert_eq!(u32::from_le_bytes([h[20], h[21], h[22], h[23]]), 48);
        assert_eq!(u32::from_le_bytes([h[24], h[25], h[26], h[27]]), 0);
    }

    #[test]
    fn write_roundtrip_layout() {
        let mut vp = VpkWriter::new();
        vp.add_file("videos/custom_bg.webm", vec![1, 2, 3, 4]).unwrap();
        vp.add_file("sounds/music/menu.vsnd_c", vec![9, 9]).unwrap();
        let mut out = Vec::new();
        vp.write_to(&mut out).unwrap();

        // Parse header.
        let tree_size = u32::from_le_bytes([out[8], out[9], out[10], out[11]]) as usize;
        let file_data_size = u32::from_le_bytes([out[12], out[13], out[14], out[15]]) as usize;
        let archive_hash_size = u32::from_le_bytes([out[16], out[17], out[18], out[19]]) as usize;

        assert_eq!(28 + tree_size + file_data_size + archive_hash_size + 48, out.len());
        // File data section holds both files back-to-back.
        assert_eq!(&out[28 + tree_size..28 + tree_size + 4], &[1, 2, 3, 4]);
        assert_eq!(&out[28 + tree_size + 4..28 + tree_size + 6], &[9, 9]);
        assert_eq!(file_data_size, 6);
    }

    #[test]
    fn rejects_duplicate_path() {
        let mut vp = VpkWriter::new();
        vp.add_file("a/b.txt", vec![1]).unwrap();
        assert!(vp.add_file("a/b.txt", vec![2]).is_err());
    }

    #[test]
    fn archive_hash_record_size() {
        let hashes = build_archive_hashes(&[0u8; 100]);
        assert_eq!(hashes.len(), ARCHIVE_HASH_RECORD_SIZE);
        // archiveIndex = 0x7FFF, offset = 0, length = 100.
        assert_eq!(
            u32::from_le_bytes([hashes[0], hashes[1], hashes[2], hashes[3]]),
            ARCHIVE_INDEX_DIR as u32
        );
        assert_eq!(u32::from_le_bytes([hashes[4], hashes[5], hashes[6], hashes[7]]), 0);
        assert_eq!(u32::from_le_bytes([hashes[8], hashes[9], hashes[10], hashes[11]]), 100);
    }

    #[test]
    fn merge_preserves_original_and_adds_override() {
        let mut vp = VpkWriter::new();
        vp.add_file("panorama/layout/original.vxml_c", vec![1, 2, 3])
            .unwrap();
        vp.add_file("sounds/music/menu.vsnd_c", vec![4, 5])
            .unwrap();
        let mut original = Vec::new();
        vp.write_to(&mut original).unwrap();

        let merged = merge_vpk(
            &original,
            &[(
                "panorama/layout/zaroga.vxml_c".to_string(),
                vec![9, 8, 7],
            )],
        )
        .unwrap();

        let files = inline_files(&merged).unwrap();
        assert_eq!(files.len(), 3);
        assert!(files
            .iter()
            .any(|(p, d)| p == "panorama/layout/original.vxml_c" && d == &[1, 2, 3]));
        assert!(files
            .iter()
            .any(|(p, d)| p == "sounds/music/menu.vsnd_c" && d == &[4, 5]));
        assert!(files
            .iter()
            .any(|(p, d)| p == "panorama/layout/zaroga.vxml_c" && d == &[9, 8, 7]));
    }

    #[test]
    fn merge_overrides_same_path() {
        let mut vp = VpkWriter::new();
        vp.add_file("panorama/layout/x.vxml_c", vec![1]).unwrap();
        let mut original = Vec::new();
        vp.write_to(&mut original).unwrap();

        let merged = merge_vpk(
            &original,
            &[("panorama/layout/x.vxml_c".to_string(), vec![2, 2])],
        )
        .unwrap();
        let files = inline_files(&merged).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].1, vec![2, 2]);
    }

    /// Parse/merge a real Dota language VPK when this machine has one. This is
    /// a no-op on machines without Dota installed; it is a regression guard for
    /// preload bytes and external chunk entries in Valve's archives.
    #[test]
    fn merge_real_language_vpk_when_present() {
        let path = std::path::Path::new(
            r"F:\SteamLibrary\steamapps\common\dota 2 beta\game\dota_russian\pak01_dir.vpk",
        );
        if !path.is_file() {
            return;
        }
        let original = std::fs::read(path).unwrap();
        let merged = merge_vpk(
            &original,
            &[(
                "panorama/layout/zaroga_probe.vxml_c".to_string(),
                vec![1, 2, 3, 4],
            )],
        )
        .unwrap();
        let files = inline_files(&merged).unwrap();
        assert!(files
            .iter()
            .any(|(p, d)| p.ends_with("zaroga_probe.vxml_c") && d == &[1, 2, 3, 4]));
        let out = std::env::temp_dir().join("zaroga_merged_test.vpk");
        std::fs::write(&out, merged).unwrap();
        eprintln!("merged real VPK written to {}", out.display());
    }

    /// Manual end-to-end fixture: merge the full ZaRoga test VPK into the
    /// real Russian language VPK. Guarded so it is a no-op elsewhere.
    #[test]
    fn build_full_merged_russian_fixture() {
        let built_path = std::path::Path::new(
            r"F:\SteamLibrary\steamapps\common\dota 2 beta\game\dota_spanish\pak01_dir.vpk",
        );
        let original_path = std::path::Path::new(
            r"F:\SteamLibrary\steamapps\common\dota 2 beta\game\dota_russian\pak01_dir.vpk",
        );
        if !built_path.is_file() || !original_path.is_file() {
            return;
        }
        let built = std::fs::read(built_path).unwrap();
        let original = std::fs::read(original_path).unwrap();
        let files = inline_files(&built).unwrap();
        let merged = merge_vpk(&original, &files).unwrap();
        let out = std::env::temp_dir().join("zaroga_merged_full.vpk");
        std::fs::write(&out, merged).unwrap();
        eprintln!("full merged fixture written to {}", out.display());
    }
}
