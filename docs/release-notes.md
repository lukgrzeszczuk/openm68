<!-- Shown as the GitHub release text. Keep each paragraph on one line: GitHub shows every line break in release text. -->
OpenM68 is a small, unofficial settings app for the Cherry Xtrfy M68 Pro wireless mouse on Windows. It is not made, endorsed or supported by Cherry.

## New in 0.2.0

- **Battery level**, next to the connection while the cable is in, and in the tray icon's tooltip. Without the cable, the window shows the last reading and when it was taken. Needs mouse firmware 1.17 or later: older firmware reports 1-2% whatever the charge, so the app hides it and suggests updating with Cherry's updater.
- **MotionSync** on or off. This is the same setting as the mouse's own button combination.
- **Polling rates up to 8000 Hz.** 2000, 4000 and 8000 Hz were measured over the wireless receiver; over the cable the mouse reports at most 1000 Hz, whatever is set. Higher rates use more battery.
- **`m68rate.exe`**, a small tool that counts how many reports per second the mouse really sends. Keep its window in front while it counts: Windows passes programs in the background only about 125 mouse reports per second.
- `m68ctl` has a new `motion-sync on|off` command.

## What it does

- Edit up to 8 DPI stages (50-26,000, optionally separate X and Y) and choose the one in use
- Polling rate: 125 to 8000 Hz (above 1000 Hz only over the wireless receiver)
- Scroll acceleration and MotionSync on or off
- Battery level and firmware version
- Backs up your original settings before the first change, with a one-click restore
- Undo, light and dark themes, tray icon, optional start with Windows

## Before you start

- **Settings and the battery level can only be read and changed while the mouse is connected by its USB cable.** Settings are saved on the mouse and keep working wirelessly.
- Tested with one M68 Pro on firmware 1.10 and 1.17, with Cherry's 8K receiver.
- The programs are not signed, so Windows SmartScreen may warn about an unknown publisher. Choose **More info**, then **Run anyway**.

## Install or update

1. If OpenM68 is running, right-click its tray icon and choose **Exit**.
2. Download `openm68-0.2.0-windows-x64.zip` and unzip it into a folder of your choice, for example `Documents\OpenM68`. To update, unzip it over the old version's folder. There is no installer.
3. Run `openm68.exe`.

"Start with Windows" remembers the program's location, so turn it off before moving the folder, and back on afterwards. Your settings backup from 0.1.0 keeps working.

To check the download, compare the result of this PowerShell command with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\openm68-0.2.0-windows-x64.zip
```

`m68ctl.exe` changes the same settings from the command line. `THIRD-PARTY-LICENSES.txt` lists the licences of the libraries built into the programs.
