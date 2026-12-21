# Updates

How OpenM68 finds and installs new versions, and what publishing a release involves.
Decided and built 2026-12-21, for version 0.3.0.

## What the user sees

- **A question, asked once:** "Look for new versions once a day?" The answer can be changed on
  the App page. **Check now** on that page works either way.
- **When there is a new version:** the App tab reads "App (update)", and the tray menu has
  "Update to X...". With daily checks on and the window closed, the tray also shows one
  notification per version. Clicking the notification or the menu item opens the App page.
- **Update:** downloads, installs and restarts the app. Nothing is installed without this click.
  **What's new** opens the release on GitHub.
- **If something goes wrong:** the reason, with **Try again** and **Download page**.

## How it works

1. The app fetches `openm68-update.txt` from the latest published release. Drafts are not
   visible to it. The tray looks every hour whether a day has passed since the last check, so
   being offline only delays it.
2. It checks the signature, and then whether the version is higher than its own. Older or equal
   versions are never installed.
3. After a click on Update it makes a folder `.openm68-update` next to the app. If that is not
   allowed, it stops there.
4. It downloads the zip and compares its size and SHA-256 with the signed file.
5. It unpacks the zip with Windows' own `tar.exe` and swaps the files. Windows allows a running
   program to be moved, so the old files go into `.openm68-update\old`. Files that are not
   part of the release are left alone. The app keeps its path and name, so "Start with
   Windows" keeps working.
6. It starts the new version with `--updated`. If that does not start, or closes within 1.5
   seconds, the old files are put back.
7. The old tray and window close, after saving any change to the mouse. The new version waits
   for that, opens, and removes `.openm68-update`.

`src/update.rs` has the signed file and the file swap, with unit tests. `src/updater.rs` has the
network and the rest. The network code is Windows' own (WinHTTP), so it uses the certificates
and proxy set in Windows.

**Keep for later versions:** the option `--updated`, the names in `src/main.rs`, the tray's
window class and `STOP` message, and the format of the signed file. The version being replaced
depends on them.

## Privacy

The app contacts only GitHub, and only for a daily check that the user agreed to or after a
click. It sends no information about the user or the mouse. GitHub sees the IP address and
the name "OpenM68", as with any download.

## Signing

`SHA256SUMS.txt` helps people check a download, but whoever can replace the zip on GitHub can
replace that file too. The updater therefore accepts only a file signed with a private key
(Ed25519) that is **not on GitHub**:

```
openm68-update 1
version=0.3.0
size=5768461
sha256=...
signature=...
```

- The public key is `PUBLIC_KEY` in `src/update.rs`.
- The private key is `%USERPROFILE%\.openm68-signing\update-key.txt` on the maintainer's PC. It is
  not encrypted: anyone who can read it can sign updates.
- **Back it up** somewhere safe and offline. If it is lost, installed copies can no longer be
  updated from the app, and everyone must download the next version by hand.
- If it leaks, make a new key (`tools\release\New-SigningKey.ps1`), publish a version with the
  new public key signed with the **old** key, and ask people to update. Copies that have not
  updated still trust the old key.
- The signature says that the maintainer signed this zip. It does not check what GitHub built,
  so try the programs before publishing.

This is separate from Windows code signing. The programs themselves are still unsigned: the
first download shows a SmartScreen warning, and Smart App Control may block the app or an
update. A blocked update is undone (step 6).

## Publishing a release

1. Update the version in `Cargo.toml` (and `Cargo.lock` with a build) and
   `docs/release-notes.md`, and commit.
2. Push a tag such as `v0.3.0`. GitHub builds a **draft** release.
3. Sign it. This downloads the zip from the draft, signs it and adds `openm68-update.txt`:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\tools\release\Sign-Update.ps1 0.3.0
   ```

4. Try the programs in `dist\release-0.3.0`.
5. Publish the draft on GitHub, as the latest release and not as a pre-release.

**Do not skip step 3.** Without `openm68-update.txt` in the latest release, update checks fail for
everyone. To withdraw a bad release, delete it or publish a higher version; copies that
already updated do not go back.

## Testing the updater

Two environment variables, read when building and never set for releases, make a test version:

| Variable | Meaning |
|---|---|
| `OPENM68_TEST_UPDATE_KEY` | Public key to accept instead of `PUBLIC_KEY` |
| `OPENM68_TEST_UPDATE_URL` | Address of a folder with the zip and `openm68-update.txt` |

Set `M68_DATA_DIR` when running it, so it does not use the real data folder. Exit the normal app
first: only one copy runs at a time.

Tested 2026-12-21 on Windows 11, with test builds 0.2.0 and 0.2.1 and a local server, from a
folder with a non-English letter in its name:

- [x] Update from the window, and from the tray's own check and notification handler (three
      full updates)
- [x] Refused with nothing changed: altered zip, altered update file, missing update file
- [x] A new version that closes at once: the old files were put back
- [x] The user's own file in the folder was kept, and `.openm68-update` was removed
- [x] HTTPS and redirects with the real GitHub address
- [ ] A read-only folder, a lost connection halfway, and the notification seen on screen
- [ ] A real update from one published release to the next (first possible after 0.3.0)
