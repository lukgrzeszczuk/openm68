<!-- Shown as the GitHub release text. Keep each paragraph on one line: GitHub shows every line break in release text. -->
OpenM68 is a small, unofficial settings app for the Cherry Xtrfy M68 Pro wireless mouse on Windows. It is not made, endorsed or supported by Cherry.

## New in 0.7.0

- **An installer.** `openm68-0.7.0-setup.exe` puts OpenM68 in a fixed folder, the Start menu and Windows' list of installed apps, so it can be removed like any other app. It installs only for your Windows account and needs no administrator rights. The zip is still there if you prefer it.

**Already using the zip?** You can keep it: open the App page, choose **Check now** and then **Update**, as before. To switch to the installed version instead, run the installer. It closes OpenM68, keeps your settings, button choices and macros, and makes "Start with Windows" start the installed copy if it was on. Afterwards you can delete the old folder.

Versions 0.1.0 and 0.2.0 cannot update themselves, so use the installer for those.

## What it does

- Edit up to 8 DPI stages (50-26,000, optionally separate X and Y) and choose the one in use
- Polling rate: 125 to 8000 Hz (above 1000 Hz only over the wireless receiver)
- Scroll acceleration and MotionSync on or off
- Remap the wheel, Back and Forward buttons to keys, shortcuts, media keys or macros, with different choices for each app
- Battery level and firmware version
- Backs up your original settings before the first change, with a one-click restore
- Updates itself from GitHub with one click, if you want
- Undo, light and dark themes, tray icon, optional start with Windows

## Before you start

- **The mouse's own settings and battery level need the USB cable.** Settings are saved on the mouse and keep working wirelessly. Button remapping and macros do not need the cable, but they work only while OpenM68 is running (it can start with Windows).
- **If you play games:** some do not allow remapping or macros, so turn remapping off for those under Apps on the Buttons page.
- Tested with one M68 Pro on firmware 1.10 and 1.17, with Cherry's 8K receiver.
- The installer and programs are not signed, so Windows SmartScreen may warn about an unknown publisher. Choose **More info**, then **Run anyway**.

## Install

**With the installer (recommended):** download `openm68-0.7.0-setup.exe` and run it. To remove OpenM68 later, use **Installed apps** in Windows Settings; it asks whether to keep your data.

**With the zip:** download `openm68-0.7.0-windows-x64.zip`, unzip it into a folder of your choice and run `openm68.exe`. "Start with Windows" remembers the program's location, so turn it off before moving the folder, and back on afterwards.

To check a download, compare the result of this PowerShell command with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\openm68-0.7.0-setup.exe
```

`m68ctl.exe` changes the mouse's own settings from the command line. `THIRD-PARTY-LICENSES.txt` lists the licences of the libraries built into the programs.
