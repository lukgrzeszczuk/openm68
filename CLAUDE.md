# OpenM68

Unofficial Windows settings app for the Cherry Xtrfy M68 Pro mouse. See [README.md](README.md)
for the layout and build, and [docs/plan.md](docs/plan.md) for status and decisions.

## Releases: always sign them

**Every release must be signed before its draft is published.** The app installs only signed
updates, and without `openm68-update.txt` in the latest release, update checks fail for everyone.

1. Update the version in `Cargo.toml` and `Cargo.lock`, and `docs/release-notes.md`. Commit.
2. Push the version tag, such as `v0.3.0`. GitHub builds a draft release.
3. Sign the draft on the maintainer's PC (needs Docker and `gh`):

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\tools\release\Sign-Update.ps1 0.3.0
   ```

4. Check that `openm68-update.txt` is attached to the draft, and try the programs in the zip in
   `dist\release-0.3.0` and the installer (`openm68-VERSION-setup.exe`) from the draft.
5. Only then publish it, as the latest release and not as a pre-release.

The private key is `%USERPROFILE%\.openm68-signing\update-key.txt`, and the maintainer has a backup.
Never print, commit, upload or share it, and never put it in GitHub secrets. Do not make a new
key or change `PUBLIC_KEY` in `src/update.rs`: installed copies accept only the current one.
The only exception is a leaked key: follow "If the key leaks" in `docs/updates.md`.
If the key is missing, stop and ask for the backup to be restored.

The release notes for 0.3.0 must say that 0.2.0 and older cannot update themselves. Details are in
[docs/updates.md](docs/updates.md).

## Rules

- Commit locally, but push commits or tags and publish releases only when asked.
- Send the mouse only commands on the allowlist in `src/protocol.rs`; see "Safety rules" in
  `docs/plan.md`.
- Never commit Cherry's firmware or updater files.
