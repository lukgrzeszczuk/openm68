<!-- Shown as the GitHub release text. Keep each paragraph on one line: GitHub shows every line break in release text. -->
OpenM68 is a small, unofficial settings app for the Cherry Xtrfy M68 Pro wireless mouse on Windows. It is not made, endorsed or supported by Cherry.

## New in 0.6.0

- **Macros.** On the Buttons page, open a button and choose **Record macro...** to record up to 100 keys and shortcuts. One click plays them once, and another click stops them. A macro can also belong to just one app.
- **Safer saving.** If your button choices cannot be read for a moment, for example because another program has the file open, OpenM68 no longer replaces them. It tells you that the change was not saved. A crash while saving does not damage them either.

Macros never repeat by themselves, and stop when an app with remapping turned off comes to the front. **Do not record passwords:** macros are saved as readable text on your PC.

Remapping and macros happen on the PC, not in the mouse, so they work only while OpenM68 is running (it can start with Windows). **If you play games:** some do not allow them, so turn remapping off for those under Apps. Many games also still see the original button, so if you do remap in a game, leave that button unassigned there.

**Updating:** from 0.3.0 or later, open the App page, choose **Check now** and then **Update**. Your button choices are kept. Versions 0.1.0 and 0.2.0 cannot update themselves, so install this one by hand (see below).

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

- **The mouse's own settings and battery level need the USB cable.** Settings are saved on the mouse and keep working wirelessly. Button remapping does not need the cable.
- Tested with one M68 Pro on firmware 1.10 and 1.17, with Cherry's 8K receiver.
- The programs are not signed, so Windows SmartScreen may warn about an unknown publisher. Choose **More info**, then **Run anyway**.

## Install, or update from 0.1.0 or 0.2.0

1. If OpenM68 is running, right-click its tray icon and choose **Exit**.
2. Download `openm68-0.6.0-windows-x64.zip` and unzip it into a folder of your choice, for example `Documents\OpenM68`. To update, unzip it over the old version's folder. There is no installer.
3. Run `openm68.exe`.

"Start with Windows" remembers the program's location, so turn it off before moving the folder, and back on afterwards. Your settings backup from earlier versions keeps working.

To check the download, compare the result of this PowerShell command with `SHA256SUMS.txt`:

```powershell
Get-FileHash .\openm68-0.6.0-windows-x64.zip
```

`m68ctl.exe` changes the same settings from the command line. `THIRD-PARTY-LICENSES.txt` lists the licences of the libraries built into the programs.
