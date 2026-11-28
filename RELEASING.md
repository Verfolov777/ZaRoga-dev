# Releasing ZaRoga

Releases are published to the public repository `Verfolov777/ZaRoga`; the source stays in `Verfolov777/ZaRoga-dev`.

For the GitHub Actions build/release process, required secrets, and manual run instructions, see [`.github/WORKFLOWS.md`](.github/WORKFLOWS.md). The manual process below remains the fallback.

## 1. Bump the version

Update the same version in:

- `package.json`
- `package-lock.json`
- `src-tauri/Cargo.toml`
- `src-tauri/Cargo.lock` (the `zaroga` package entry)
- `src-tauri/tauri.conf.json`
- `src/App.tsx` (fallback label, optional)

## 2. Build and sign

The signing key is stored outside the repository:

- `%USERPROFILE%\.tauri\zaroga.key`
- `%USERPROFILE%\.tauri\zaroga.key.password`

Back these files up. If the key or password is lost, existing installs cannot receive new updates.

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\zaroga.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content "$env:USERPROFILE\.tauri\zaroga.key.password" -Raw).Trim()
node node_modules/@tauri-apps/cli/tauri.js build
```

Outputs:

- `src-tauri/target/release/ZaRoga.exe` — portable build
- `src-tauri/target/release/bundle/nsis/ZaRoga_<version>_x64-setup.exe` — installer
- `src-tauri/target/release/bundle/nsis/ZaRoga_<version>_x64-setup.exe.sig` — updater signature

## 3. Create `latest.json`

The updater reads `https://github.com/Verfolov777/ZaRoga/releases/latest/download/latest.json`.

```json
{
  "version": "X.Y.Z",
  "notes": "Release notes",
  "pub_date": "2026-01-01T00:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<content of ZaRoga_X.Y.Z_x64-setup.exe.sig>",
      "url": "https://github.com/Verfolov777/ZaRoga/releases/download/vX.Y.Z/ZaRoga_X.Y.Z_x64-setup.exe"
    }
  }
}
```

The signature value is the raw text from the `.sig` file. It is not a URL or a file path.

## 4. Publish

Upload `latest.json`, the installer, the `.sig` file and the portable exe to the **latest** release:

```powershell
gh release create vX.Y.Z --repo Verfolov777/ZaRoga --title "ZaRoga X.Y.Z" --notes-file notes.md --latest `
  ZaRoga-X.Y.Z-win64.exe `
  ZaRoga_X.Y.Z_x64-setup.exe `
  ZaRoga_X.Y.Z_x64-setup.exe.sig `
  latest.json `
  SHA256SUMS.txt
```

Mark the release as latest; the updater endpoint resolves `releases/latest`.

> **Linux artifacts:** The CI builds `.deb` and `.AppImage` packages, but background installation into Dota 2 via Proton/Wine has not been verified. Treat Linux releases as experimental until manually tested.

## Notes

- Never commit the private key or its password.
- The updater only installs signed artifacts, so the `.sig` file must match the uploaded installer exactly.
- The app checks for updates at startup and every 6 hours when auto-update is enabled.
- Installing an update on Windows closes the app, runs the NSIS installer and restarts the new version.
