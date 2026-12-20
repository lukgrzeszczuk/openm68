<!-- Shown as the GitHub release text. Keep each paragraph on one line: GitHub shows every line break in release text. -->
First release of OpenM68, a small, unofficial settings app for the Cherry Xtrfy M68 Pro wireless mouse on Windows. It is not made, endorsed or supported by Cherry.

## What it does

- Edit up to 8 DPI stages (50-26,000, optionally separate X and Y) and choose the one in use
- Polling rate: 125, 250, 500 or 1000 Hz
- Scroll acceleration on or off
- Backs up your original settings before the first change, with a one-click restore
- Undo, light and dark themes, tray icon, optional start with Windows

## Before you start

- **Settings can only be changed while the mouse is connected by its USB cable.** They are saved on the mouse and keep working wirelessly.
- Tested with one M68 Pro on firmware 1.10.
- The programs are not signed, so Windows SmartScreen may warn about an unknown publisher. Choose **More info**, then **Run anyway**.

## Install

1. Download `openm68-0.1.0-windows-x64.zip` and unzip it into a folder of your choice, for example `Documents\OpenM68`. There is no installer.
2. Run `openm68.exe`.

"Start with Windows" remembers the program's location, so turn it off before moving the folder, and back on afterwards.

To check the download, compare the result of this PowerShell command with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\openm68-0.1.0-windows-x64.zip
```

`m68ctl.exe` changes the same settings from the command line. `THIRD-PARTY-LICENSES.txt` lists the licences of the libraries built into the programs.
