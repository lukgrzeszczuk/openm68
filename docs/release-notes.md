<!-- Shown as the GitHub release text. Keep each paragraph on one line: GitHub shows every line break in release text. -->
OpenM68 is a small, unofficial settings app for the Cherry Xtrfy M68 Pro wireless mouse on Windows. It is not made, endorsed or supported by Cherry.

## New in 0.3.0

- **Updates from inside the app.** OpenM68 asks once whether it may look for new versions daily. When there is one, it tells you, and **Update** on the App page downloads it, installs it and restarts the app. Nothing is installed without that click.
- **Check now** on the App page looks for a new version at any time.
- Updates must be signed by the maintainer, or the app refuses them. If a new version does not start, the old one is put back.
- The app contacts only GitHub for this, and sends nothing about you or your mouse. GitHub sees your IP address, as with any download.

**Versions 0.1.0 and 0.2.0 cannot update themselves, so install this one by hand** (see below). Later versions can be installed from the app.

## What it does

- Edit up to 8 DPI stages (50-26,000, optionally separate X and Y) and choose the one in use
- Polling rate: 125 to 8000 Hz (above 1000 Hz only over the wireless receiver)
- Scroll acceleration and MotionSync on or off
- Battery level and firmware version
- Backs up your original settings before the first change, with a one-click restore
- Updates itself from GitHub with one click, if you want
- Undo, light and dark themes, tray icon, optional start with Windows

## Before you start

- **Settings and the battery level can only be read and changed while the mouse is connected by its USB cable.** Settings are saved on the mouse and keep working wirelessly.
- Tested with one M68 Pro on firmware 1.10 and 1.17, with Cherry's 8K receiver.
- The programs are not signed, so Windows SmartScreen may warn about an unknown publisher. Choose **More info**, then **Run anyway**.

## Install, or update from 0.1.0 or 0.2.0

1. If OpenM68 is running, right-click its tray icon and choose **Exit**.
2. Download `openm68-0.3.0-windows-x64.zip` and unzip it into a folder of your choice, for example `Documents\OpenM68`. To update, unzip it over the old version's folder. There is no installer.
3. Run `openm68.exe`.

"Start with Windows" remembers the program's location, so turn it off before moving the folder, and back on afterwards. Your settings backup from earlier versions keeps working.

To check the download, compare the result of this PowerShell command with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\openm68-0.3.0-windows-x64.zip
```

`m68ctl.exe` changes the same settings from the command line. `THIRD-PARTY-LICENSES.txt` lists the licences of the libraries built into the programs.
