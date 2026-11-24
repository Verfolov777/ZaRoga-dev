//! `.vsnd_c` audio wrapper (Source 2 sound container).
//!
//! The real `.vsnd_c` is a KV3 **binary** resource that references external
//! `.wav`/`.mp3` files rather than embedding them. Its exact layout is not
//! stable or public, so this module produces a best-effort container: a KV3
//! *text* header block carrying the sound metadata (codec, sample rate,
//! channels, loop points) followed by the raw audio payload. The header
//! structure is isolated in [`format_header`] so it can be tuned against a live
//! client without touching the rest of the module.

use crate::error::{AppError, AppResult};
use crate::ipc_contracts::GameAudioEvent;

/// Map a game audio event to the resource path that overrides the default
/// music pack. `Menu` additionally aliases `menu_dashboard.vsnd_c` (see
/// [`event_aliases`]).
pub fn event_to_vsnd_path(event: GameAudioEvent) -> &'static str {
    match event {
        GameAudioEvent::Menu => "sounds/music/menu.vsnd_c",
        GameAudioEvent::GameStart => "sounds/music/game_start.vsnd_c",
        GameAudioEvent::HeroSelect => "sounds/music/hero_select.vsnd_c",
        GameAudioEvent::Victory => "sounds/music/victory.vsnd_c",
        GameAudioEvent::Defeat => "sounds/music/defeat.vsnd_c",
    }
}

/// Extra override paths for events that map to more than one sound file.
pub fn event_aliases(event: GameAudioEvent) -> &'static [&'static str] {
    match event {
        GameAudioEvent::Menu => &["sounds/music/menu_dashboard.vsnd_c"],
        _ => &[],
    }
}

/// Metadata extracted from the input audio, used to fill the KV3 header.
struct AudioMeta {
    /// Human-readable codec tag for the header (`pcm`, `mp3`).
    codec: &'static str,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    loop_start: u32,
    loop_end: u32,
    /// The raw audio bytes embedded after the header.
    payload: Vec<u8>,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Parse a RIFF/WAVE file: walk chunks to find `fmt ` (sample rate, channels,
/// bit depth) and `data` (the PCM payload).
fn parse_wav(input: &[u8]) -> AppResult<AudioMeta> {
    let mut off = 12usize; // skip "RIFF" + size + "WAVE"
    let mut fmt = None;
    let mut data: Option<&[u8]> = None;

    while off + 8 <= input.len() {
        let id = &input[off..off + 4];
        let size = u32_at(input, off + 4) as usize;
        let body = off + 8;
        if body + size > input.len() {
            break; // truncated chunk; stop parsing
        }

        match id {
            b"fmt " => {
                // Standard PCM fmt chunk is >= 16 bytes.
                if size >= 16 {
                    let channels = u16_at(input, body + 2);
                    let sample_rate = u32_at(input, body + 4);
                    let bits = u16_at(input, body + 14);
                    fmt = Some((channels, sample_rate, bits));
                }
            }
            b"data" => {
                data = Some(&input[body..body + size]);
            }
            _ => {}
        }

        // Chunks are word-aligned (padded to even length).
        off = body + size + (size & 1);
    }

    let (channels, sample_rate, bits) = fmt.unwrap_or((2, 44100, 16));
    let payload = data.unwrap_or(&[]).to_vec();
    if payload.is_empty() {
        return Err(AppError::Invalid(
            "WAV file contains no 'data' chunk".into(),
        ));
    }

    let channels = if channels == 0 { 1 } else { channels };
    let bytes_per_sample = ((bits.max(8) as u32) / 8).max(1);
    let num_samples = payload.len() as u32 / (bytes_per_sample * channels as u32);

    Ok(AudioMeta {
        codec: "pcm",
        sample_rate,
        channels,
        bits_per_sample: bits,
        loop_start: 0,
        loop_end: num_samples,
        payload,
    })
}

fn is_mp3(input: &[u8]) -> bool {
    if input.len() >= 3 && &input[0..3] == b"ID3" {
        return true;
    }
    // MPEG frame sync: 0xFF followed by three set bits.
    input.len() >= 2 && input[0] == 0xFF && (input[1] & 0xE0) == 0xE0
}

/// MP3 sample rate/channels are per-frame; use the caller's hint (2 channels
/// assumed). The compressed payload is embedded whole.
fn parse_mp3(input: &[u8], sample_rate_hint: u32) -> AppResult<AudioMeta> {
    let sample_rate = if sample_rate_hint > 0 { sample_rate_hint } else { 44100 };
    Ok(AudioMeta {
        codec: "mp3",
        sample_rate,
        channels: 2,
        bits_per_sample: 0,
        // Compressed streams don't carry a sample count here; loop metadata is
        // left open so the engine can derive it (or until it is measured).
        loop_start: 0,
        loop_end: 0,
        payload: input.to_vec(),
    })
}

fn inspect(input: &[u8], sample_rate_hint: u32) -> AppResult<AudioMeta> {
    if input.len() >= 12 && &input[0..4] == b"RIFF" && &input[8..12] == b"WAVE" {
        parse_wav(input)
    } else if is_mp3(input) {
        parse_mp3(input, sample_rate_hint)
    } else {
        Err(AppError::Invalid(
            "unsupported audio: expected WAV (RIFF/WAVE) or MP3; \
             FLAC/OGG/M4A must be transcoded to WAV or MP3 first"
                .into(),
        ))
    }
}

/// Build the KV3 text header block for a sound's metadata.
///
/// This is the single place that encodes the `.vsnd_c` header structure, kept
/// isolated so it can be validated/tuned against the live client. The KV3 text
/// encoding and generic format UUIDs are the standard Source 2 ones.
fn format_header(meta: &AudioMeta, payload_offset: usize) -> String {
    let mut s = String::new();
    s.push_str(
        "<!-- kv3 encoding:text:version{e21c7f3c-8a33-41c5-9977-a76d3a32aa0d} \
         format:generic:version{7412167c-06e9-4698-aff2-e63eb5901e74} -->\n",
    );
    s.push_str("{\n");
    s.push_str(&format!("\tm_strCodec = \"{}\"\n", meta.codec));
    s.push_str(&format!("\tm_nSampleRate = {}\n", meta.sample_rate));
    s.push_str(&format!("\tm_nChannels = {}\n", meta.channels));
    s.push_str(&format!("\tm_nBitsPerSample = {}\n", meta.bits_per_sample));
    s.push_str("\tm_bLoop = true\n");
    s.push_str(&format!("\tm_nLoopStart = {}\n", meta.loop_start));
    s.push_str(&format!("\tm_nLoopEnd = {}\n", meta.loop_end));
    s.push_str(&format!("\tm_nPayloadOffset = {}\n", payload_offset));
    s.push_str(&format!("\tm_nPayloadLength = {}\n", meta.payload.len()));
    s.push_str("}\n");
    s
}

/// Assemble the full `.vsnd_c`: KV3 header + raw audio payload.
fn build_vsnd(meta: &AudioMeta) -> Vec<u8> {
    // The header records the offset where the payload begins, which is the
    // header's own length. Settle it with a fixed-point pass (stable after the
    // first iteration since the header is only a few hundred bytes).
    let mut header = format_header(meta, 0);
    for _ in 0..8 {
        let next = format_header(meta, header.len());
        if next.len() == header.len() {
            break;
        }
        header = next;
    }

    let mut out = header.into_bytes();
    out.extend_from_slice(&meta.payload);
    out
}

/// Wrap WAV or MP3 audio bytes into a best-effort `.vsnd_c` container.
pub fn wrap_vsnd_c(input_wav_or_mp3: &[u8], sample_rate_hint: u32) -> AppResult<Vec<u8>> {
    let meta = inspect(input_wav_or_mp3, sample_rate_hint)?;
    Ok(build_vsnd(&meta))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_wav(sample_rate: u32, channels: u16, bits: u16, samples: &[u8]) -> Vec<u8> {
        // Minimal 16-bit PCM WAV with a `fmt ` and `data` chunk.
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&0u32.to_le_bytes()); // placeholder size
        w.extend_from_slice(b"WAVE");
        // fmt chunk
        w.extend_from_slice(b"fmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes()); // PCM
        w.extend_from_slice(&channels.to_le_bytes());
        w.extend_from_slice(&sample_rate.to_le_bytes());
        let byte_rate = sample_rate * channels as u32 * (bits as u32 / 8);
        w.extend_from_slice(&byte_rate.to_le_bytes());
        let block_align = channels * (bits / 8);
        w.extend_from_slice(&block_align.to_le_bytes());
        w.extend_from_slice(&bits.to_le_bytes());
        // data chunk
        w.extend_from_slice(b"data");
        w.extend_from_slice(&(samples.len() as u32).to_le_bytes());
        w.extend_from_slice(samples);
        // fix RIFF size
        let riff_size = (w.len() - 8) as u32;
        w[4..8].copy_from_slice(&riff_size.to_le_bytes());
        w
    }

    #[test]
    fn detects_and_parses_wav() {
        let wav = make_wav(48000, 2, 16, &[0u8; 8]);
        let out = wrap_vsnd_c(&wav, 44100).unwrap();
        assert!(out.len() > 8);
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("m_nSampleRate = 48000"));
        assert!(text.contains("m_nChannels = 2"));
        assert!(text.contains("m_strCodec = \"pcm\""));
        // payload (8 bytes of samples) follows the header.
        assert!(out.ends_with(&[0u8; 8]));
    }

    #[test]
    fn detects_mp3_via_frame_sync() {
        let mp3 = vec![0xFF, 0xFB, 0x90, 0x00, 0x11, 0x22, 0x33];
        let out = wrap_vsnd_c(&mp3, 44100).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("m_strCodec = \"mp3\""));
        assert!(out.ends_with(&mp3));
    }

    #[test]
    fn rejects_unsupported() {
        let junk = b"OggS not actually valid but not wav/mp3".to_vec();
        assert!(wrap_vsnd_c(&junk, 44100).is_err());
    }

    #[test]
    fn event_paths() {
        assert_eq!(event_to_vsnd_path(GameAudioEvent::Menu), "sounds/music/menu.vsnd_c");
        assert_eq!(event_to_vsnd_path(GameAudioEvent::Victory), "sounds/music/victory.vsnd_c");
        assert_eq!(event_aliases(GameAudioEvent::Menu), &["sounds/music/menu_dashboard.vsnd_c"]);
        assert_eq!(event_aliases(GameAudioEvent::Defeat).len(), 0);
    }
}
