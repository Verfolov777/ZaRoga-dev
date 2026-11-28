# GitHub Actions guide

This repository has two workflows. They build the app on GitHub-hosted runners; you do not need a local Rust/WebView2 toolchain to produce CI binaries.

| Workflow | File | When it runs | What it produces | Creates a release? |
| --- | --- | --- | --- | --- |
| **Build** | `workflows/build.yml` | Every push to `main`, every pull request targeting `main`, or manually | Windows NSIS installer and Linux `.deb`/`.AppImage` as **workflow artifacts**, unsigned | **No** |
| **Release** | `workflows/release.yml` | Push of a tag matching `v*` (for example `v0.5.3`), or manually | Signed installers, updater signatures, `latest.json`, and a **draft GitHub release** | **Yes, draft only** |

Both workflows build **Windows x64** and **Linux x64**. A failure on one OS does not cancel the other (`fail-fast: false`). Builds normally take tens of minutes; subsequent runs are faster when the Rust/npm caches are warm.

> **Linux status: experimental.** The Linux build compiles successfully, but background installation into Dota 2 via Proton/Wine has not been verified. Do not publish Linux artifacts as the primary release until manually tested.

---

## 1. One-time setup (repository owner/admin)

People with only write access can run the workflows, but only an owner/admin can configure secrets, variables, and workflow permissions.

### Required for ordinary CI builds

Nothing. **Build** uses no secrets and does not publish anything.

### Required before running Release

1. Open **Settings → Actions → General → Workflow permissions** and select **Read and write permissions** if releases cannot be created.

2. **Create a GitHub Environment** (recommended for secret isolation):
   - Go to **Settings → Environments → New environment**, name it `release`.
   - Enable **Required reviewers** and add the repository owner/maintainers.
   - Optionally restrict deployment branches to `release` and tags `v*`.
   - Add the secrets below to this environment instead of repository-level secrets.
   - **Note:** Environment secrets in private repositories require **GitHub Pro / Team / Enterprise**.

   **Approval workflow:** When required reviewers are configured, each job with `environment: release` needs separate approval:
   - `precheck` job (validates secrets before building)
   - `Windows x64` build job
   - `Linux x64` build job

   This means **3 approvals per release**. If this is too many for your workflow, store the signing key in **repository secrets** instead of environment secrets, and keep only `RELEASE_TOKEN` in the environment. The `precheck` job will then read the repository-level key without needing approval.

3. Open **Settings → Secrets and variables → Actions → Secrets** (or the `release` environment's secrets) and add:
   - `TAURI_SIGNING_PRIVATE_KEY` — the **contents** of the existing `zaroga.key` updater private key, not a Windows file path. Never commit this key.
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — the key password, if one is set.

   **Note:** The `precheck` job has `environment: release` and will see secrets from either the environment or repository level. If you store the key in repository secrets, `precheck` works without approval; `publish-tauri` jobs will still need approval to access `RELEASE_TOKEN` from the environment.

4. If the release must go to the public repository `Verfolov777/ZaRoga` (as described in `RELEASING.md`), also add:
   - Secret `RELEASE_TOKEN`: a **fine-grained** personal access token with **only** `Contents: Read & Write` on `Verfolov777/ZaRoga`. Do not grant Actions, Secrets, or Administration access. Rotate this token regularly (every 90 days). The automatic `GITHUB_TOKEN` cannot write to another repository.
   - Under **Variables**, add `RELEASE_OWNER=Verfolov777`, `RELEASE_REPO=ZaRoga`, and `RELEASE_COMMITISH=<default branch of ZaRoga, usually main>`. The last value is required because a tag in the public repository cannot point at a commit that exists only in `ZaRoga-dev`.

If the variables are omitted, the draft release is created in the repository where the workflow runs. In that case it will **not** update the app's configured updater feed.

---

## 2. Routine development: use Build

### Automatic runs (preferred)

- Open or update a pull request to `main`: Build starts automatically.
- Push to `main`: Build starts automatically.

Wait for both **Windows x64** and **Linux x64** jobs. Green jobs mean the frontend, Rust code, and platform bundles compiled successfully on clean machines.

### Manual run

Use this when you need installers from a clean runner, want to test a branch without a PR, or need to confirm that a CI failure is reproducible:

1. Open **Actions → Build**.
2. Click **Run workflow**.
3. Select the branch and click **Run workflow** again.

You need write access to the repository to see the **Run workflow** button. Do not start duplicate manual runs for a commit that is already being built automatically.

### Download the result

Open the completed run and scroll to **Artifacts**. Names start with `Windows x64-...` and `Linux x64-...`. Artifact retention is controlled by the repository's GitHub settings.

> **Linux artifacts are experimental.** They compile successfully, but background installation into Dota 2 via Proton/Wine is unverified. Test manually before distributing.

CI bundles are intentionally **unsigned** (`--no-sign`), so updater `.sig` files and `latest.json` are not expected here. Test the application/installer itself, not automatic updates.

---

## 3. Publishing a version: use Release

Run this only for an actual release, not to test compilation.

1. Bump the version everywhere listed in `RELEASING.md` and merge that change. The version in `src-tauri/tauri.conf.json` is what the workflow puts into `v__VERSION__`.
2. Choose one trigger:
   - **Tag trigger:** create and push `vX.Y.Z`, where `X.Y.Z` matches the version in the config.
   - **Manual trigger:** **Actions → Release → Run workflow**, normally from `main`.
3. The short **Check signing secrets** job runs first. If it fails, ask an admin to configure the secrets; this avoids wasting a long build.
4. Wait for **both** platform jobs to finish. They run sequentially (`max-parallel: 1`) to avoid a race condition when both update `latest.json`. Each job uploads its assets and merges its platform entry into the shared `latest.json`.
5. Open **Releases**, find the draft named `ZaRoga X.Y.Z`, and verify at least:
   - Windows NSIS installer and its `.sig`;
   - Linux `.deb`/`.AppImage` and their signatures (**experimental** — verify manually before publishing);
   - Windows portable exe (built separately with `--no-bundle`);
   - `latest.json` containing both `windows-x86_64` and `linux-x86_64` entries.
6. Edit the notes if needed and **publish** the release. Mark it as **Latest** if it is the current stable version.
7. If publishing to `Verfolov777/ZaRoga`, verify `https://github.com/Verfolov777/ZaRoga/releases/latest/download/latest.json` in a browser. Only then will installed apps see the update.

Pushing another tag or pressing **Run workflow** again for the same version updates/reuses that version's release; avoid doing this unless you intentionally rebuilt the same version.

---

## 4. Permissions and timing cheat sheet

| Situation | What to do |
| --- | --- |
| You only want to review code | No manual run needed; inspect the PR's Build checks |
| You changed frontend/Rust code | Open a PR and wait for Build |
| You need a test installer without releasing | Manually run **Build**, then download artifacts |
| You are ready to publish a bumped version | Run **Release** once, wait for both jobs, review and publish the draft |
| A run failed | Open the failed job log first; do not repeatedly rerun without reading it |
| You lack the Run workflow button | Ask a maintainer with write access; setup issues require an admin |

For private repositories, remember that GitHub-hosted runner time consumes the account's Actions minutes. Prefer automatic PR builds over unnecessary manual runs.

---

## 5. Common problems

| Symptom | Likely cause / fix |
| --- | --- |
| `Check signing secrets` fails immediately | `TAURI_SIGNING_PRIVATE_KEY` is missing or empty; an admin must add it |
| `Resource not accessible by integration` while creating a release | Enable read/write workflow permissions, or provide `RELEASE_TOKEN` for a cross-repository release |
| Release appeared in `ZaRoga-dev` instead of `ZaRoga` | `RELEASE_OWNER`, `RELEASE_REPO`, `RELEASE_COMMITISH`, and `RELEASE_TOKEN` were not configured |
| `latest.json` has only one platform | Usually the other platform job has not finished or failed; inspect both jobs before publishing |
| No `.sig` files in Build artifacts | Expected: CI deliberately builds unsigned bundles |
| A fork PR cannot access secrets | Normal GitHub behavior; Build is designed to work without them |
| Linux dependency errors | Compare the apt step with the current Tauri v2 Linux prerequisites before changing Rust code |

## 6. Safety properties

- **Build** has read-only repository permissions and never creates tags or releases.
- **Release** creates a **draft**, so a human must approve the public release.
- Private keys and tokens belong only in GitHub Secrets, never in workflow files or Git history.
- The workflows do not push source-code changes back to the repository.

---

## 7. Instructions for AI coding agents

These rules apply to Copilot, OpenCode, Claude, ChatGPT, and similar assistants working in this repository. They supplement, not replace, the repository's other agent instructions and the human user's current request.

### 7.1 Read before changing anything

Read these files first:

1. `.github/workflows/build.yml`
2. `.github/workflows/release.yml`
3. This guide
4. `RELEASING.md`
5. `package.json`
6. `src-tauri/tauri.conf.json`

Do not infer the CI design from a generic Tauri template alone. This project has updater signing enabled and a separate public release repository, so generic examples can break it.

### 7.2 Authority and prohibited actions

Unless the human user explicitly approves the exact action in the current conversation:

- Do **not** commit, push, open a PR, create/publish a release, push a tag, or trigger **Release** through the API/CLI.
- Do **not** run `gh release ...`, `git push`, or `git tag` as a "verification" step.
- Do **not** request, print, copy, upload, or exfiltrate signing keys, tokens, or other secrets.
- Do **not** weaken workflow permissions, add `pull_request_target`, disable updater signing in **Release**, or change a draft release into an automatically published one.
- Do **not** add workflow steps that echo environment variables or secrets for debugging.

Local file edits, read-only inspection, and YAML/static validation are allowed. After editing, report exactly what changed and state that no real GitHub Actions run has verified it unless you actually observed such a run.

### 7.3 Established invariants — preserve them

If a change violates one of these, stop and explain the trade-off to the user instead of silently proceeding.

**Build (`build.yml`):**

- Must remain a build-only workflow: no `tagName`, `releaseName`, or `releaseId` inputs to `tauri-action`.
- Must keep `permissions: contents: read`.
- Must pass `--no-sign`; CI artifacts are intentionally unsigned and require no secrets.
- Must build Windows NSIS and Linux `deb,appimage`, with `fail-fast: false`.
- Must not create or update `latest.json`, tags, or releases.

**Release (`release.yml`):**

- Must retain the early signing-secret `precheck` job.
- Must provide `TAURI_SIGNING_PRIVATE_KEY` and its optional password to the build.
- Must keep `releaseDraft: true`; a human reviews and publishes the draft.
- Must keep `uploadUpdaterJson: true` and prefer NSIS for the Windows updater entry.
- Must preserve cross-repository support through `RELEASE_TOKEN`, `RELEASE_OWNER`, `RELEASE_REPO`, and `RELEASE_COMMITISH`.
- Must wait for/produce both platform jobs; `latest.json` is expected to contain Windows and Linux entries only after both succeed.

**Shared Tauri details:**

- The project uses the standard root `package.json` plus `src-tauri/` layout. Do **not** set `projectPath: src-tauri`; automatic discovery is intentional.
- Do **not** add a separate frontend `npm run build` step: `build.beforeBuildCommand` already runs it.
- `dtolnay/rust-toolchain` uses the input name `targets`, not `target`.
- Platform bundles are selected with CLI `--bundles`; do not edit `bundle.targets` in `tauri.conf.json` just for CI.
- Linux builds use `ubuntu-22.04` deliberately for broader glibc compatibility. Do not casually switch to `ubuntu-latest`.
- Do not add empty Windows certificate fields to `tauri.conf.json`. Code-signing configuration is separate from updater signing and must not be invented.

### 7.4 Safe verification procedure

After modifying a workflow, run local static checks and show their results:

```bash
# YAML syntax (PyYAML must already be available; do not install packages globally just for this)
python3 - <<'PY'
import yaml
for path in ('.github/workflows/build.yml', '.github/workflows/release.yml'):
    with open(path, encoding='utf-8') as f:
        yaml.safe_load(f)
    print(path + ': YAML OK')
PY

# Review the actual patch and ensure no unrelated project files changed
git status --short
git diff --check
git diff -- .github RELEASING.md
```

If `actionlint` is already installed, also run `actionlint .github/workflows/*.yml`. Do not claim that YAML validation proves runtime success: it does not validate GitHub expressions, runner images, Tauri compilation, secrets, release permissions, or artifact contents.

For Rust/frontend changes, prefer the automatic **Build** PR check. A full local `tauri build` is optional and only appropriate when the user wants it and all platform prerequisites are installed.

### 7.5 When the workflow design changes

In the same change, update this guide and, when relevant, `RELEASING.md`. Keep documentation consistent with the YAML: triggers, operating systems, bundle types, artifact/release behavior, secret names, and variable names are all contractual.

When diagnosing failures, quote the exact log message and distinguish these cases:

- missing updater private key (release precheck/build signing);
- GitHub token permission failure;
- wrong release repository/variables;
- one platform job still running or failed, causing an incomplete `latest.json`;
- missing Linux system packages;
- ordinary source compilation failure.

Do not "fix" a signing or permission error by deleting the safety check or publishing unsigned update metadata.

### 7.6 Authoritative references for future research

Prefer current primary sources over memory:

- Tauri v2 GitHub pipeline: `https://v2.tauri.app/distribute/pipelines/github/`
- `tauri-action` inputs and examples: `https://github.com/tauri-apps/tauri-action`
- Tauri updater environment variables and signing behavior: `https://github.com/tauri-apps/tauri` (notably `crates/tauri-cli/ENVIRONMENT_VARIABLES.md` and `crates/tauri-cli/src/bundle.rs`)
- GitHub workflow syntax, permissions, secrets, and `workflow_dispatch`: `https://docs.github.com/actions`

Pin claims to the version documented in the workflow (`tauri-apps/tauri-action@v1`) and recheck inputs before upgrading the action.
