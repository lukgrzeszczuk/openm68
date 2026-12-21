# Installer

Built 2026-12-21, for 0.7.0. The zip stays available for people who prefer it.

## What it does

`openm68-VERSION-setup.exe` installs OpenM68 for the current Windows account, without
administrator rights:

- The programs and licences go into `%LOCALAPPDATA%\Programs\OpenM68`. The user can write there, so
  updates from inside the app keep working ([updates.md](updates.md)).
- It adds a Start menu shortcut and an entry in Windows' list of installed apps.
- A running OpenM68 is closed first, wherever it runs from, in the same way as with **Exit**. If its
  tray icon was running, it is started again afterwards.
- "Start with Windows" is not turned on. If it is on already, it is changed to the installed copy, so
  someone who used the zip can simply run the installer and then delete the old folder.
- Before replacing a newer version with an older one, it asks.
- If one of the programs is in use, it stops before changing anything.

The uninstaller closes the app, removes its own files, the shortcut, the list entry and
"Start with Windows" (only if that starts this copy). Other files in the folder stay. It asks whether
to delete the data in `%APPDATA%\openm68` too; the answer is no unless the user chooses otherwise,
because the backup of the mouse's original settings is there. It does not change the mouse.

## Without questions

`openm68-VERSION-setup.exe /S` installs silently, and `/D=C:\Some folder` (last, without quotes)
chooses another folder. `uninstall.exe /S` removes it silently and keeps the data. Exit codes:

| Code | Meaning |
|---|---|
| 0 | Done |
| 1 | Cancelled |
| 2 | The files could not be written |
| 3 | Not 64-bit Windows 10 or 11 |
| 4 | OpenM68 or one of its tools could not be closed |

## How it is built

`tools/installer/openm68.nsi` is an [NSIS](https://nsis.sourceforge.io) script, and NSIS is part of the
Docker build image. The release workflow adds the installer to each draft. To build it locally:

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1 -Installer
```

The side picture, `assets/installer.bmp`, is drawn by `tools/make_icon.py`.

The installer is not signed for Windows, so SmartScreen warns about it like about the programs.
`openm68-update.txt` covers only the zip, which is what the updater downloads.

## Keep for later versions

- The folder, the registry key `Uninstall\OpenM68` and the names in `src/main.rs` and `src/tray.rs`
  that the installer uses to find and close a running copy.
- The app writes its version to the list of installed apps when it starts after an update
  (`record_version` in `src/system.rs`). The uninstaller itself is replaced only by running a newer
  installer. If a release gets an additional file, an older uninstaller leaves that file behind.

## Tested

2026-12-21 on Windows 11, with test installers that use other names, so the maintainer's own copy
was not touched. Test names can be given in `NSIS_OPTIONS` (`NAME`, `TRAY_LOCK`, `TRAY_CLASS`,
`WINDOW_LOCK` and `DATA`), with the same names changed in a copy of the app.

- [x] First install, silent and by clicking through; files, list entry and shortcut
- [x] The version in the list after the app's files were replaced by a newer version
- [x] Installing over a running copy with its window open; the tray came back
- [x] "Start with Windows" moved to the installed copy, and left alone when it starts another copy
- [x] A program in use: refused, nothing changed
- [x] An older version over a newer one: asked, and refused
- [x] Uninstalling while the app runs, keeping a user's file in the folder; data kept or deleted as chosen
- [x] Another folder, with spaces and a non-English letter
- [ ] The complete one-click update in an installed copy, with a published release
- [ ] Windows 10, and an account without administrator rights
- [x] The installer made by GitHub for 0.7.0 contains the same files as the zip
- [x] Installing with it on the maintainer's PC, over a running 0.6.0 from the zip: files, list entry,
      shortcut and "Start with Windows" are right
