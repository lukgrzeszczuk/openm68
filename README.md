# OpenM68

A small, unofficial settings app for the **Cherry Xtrfy M68 Pro** wireless mouse on Windows.
The mouse has no official software; OpenM68 lets you change its saved settings from the PC,
remap its buttons and play macros.

> OpenM68 is not made, endorsed or supported by Cherry. Cherry and Xtrfy are trademarks
> of their owners. Use it at your own risk.

![The Mouse page, with DPI stages, polling rate and other settings](docs/images/screenshot.png)

## What it does

- Edit up to 8 DPI stages (50-26,000, optionally separate X and Y) and choose the one in use
- Polling rate: 125 to 8000 Hz (above 1000 Hz only over the wireless receiver; over the cable
  the mouse reports at most 1000 Hz)
- Scroll acceleration on or off
- MotionSync on or off
- [Remap the wheel, Back and Forward buttons](#remapping-buttons) to keys, shortcuts, media keys or
  macros, also over wireless, with different choices for each app
- Shows the mouse's firmware version and battery level (in the window and the tray tooltip)
- Backs up your original settings before the first change, with a one-click restore
- Updates itself from GitHub with one click, if you want
- Undo for the last change, light and dark themes, tray icon, optional start with Windows

It is light: one 10 MB program, about 2 MB of memory in the tray and about 6 MB more while the
settings window is open.

## Good to know

- **The mouse's own settings can only be changed while it is connected by its USB cable.** They
  are saved on the mouse and keep working wirelessly. The wireless receiver does not pass settings
  to the mouse; see [docs/protocol.md](docs/protocol.md). Button remapping and macros do not need
  the cable.
- The switch under the mouse chooses what the mouse's own button adjusts: CPI (pointer speed),
  PR (polling rate) or DT (debounce). Debounce can only be changed there, and so can the
  lift-off distance (1 or 2 mm), which uses one of the mouse's button combinations.
- The battery level can only be read while the cable is connected; afterwards the app shows
  the last reading and when it was taken. It needs mouse firmware 1.17 or later (Cherry's
  updater is on their downloads page): older firmware reports 1-2% whatever the charge.
- Tested with one M68 Pro on firmware 1.10 and 1.17. The M64 Pro probably works too, but is untested.
- Windows may warn that the program is from an unknown publisher, because it has no Windows
  code-signing certificate. Updates are checked separately; see [Updating](#updating).

## Remapping buttons

![The Buttons page, with choices for all apps and for two apps](docs/images/screenshot-buttons.png)

On the **Buttons** page, choose what the wheel button, Back and Forward do: copy, paste, undo,
media and volume keys, any key or shortcut you record with **Other keys...**, a macro, or nothing.

**It works only while OpenM68 is running,** because the PC does the remapping, not the mouse.
**Start with Windows** on the App page keeps it running. Other mice are not affected.

### Macros

A macro is a series of up to 100 keys and shortcuts. Choose **Record macro...**, type the keys, check
the steps and click **Save**. If you type very fast, two keys can end up in the wrong order: use
**Remove last** and type them again.

- One click plays the macro once, with a short pause between the steps. Another click stops it.
- It never repeats by itself, also not while you hold the button.
- **Do not record passwords.** Macros are saved as readable text on your PC.

### Different choices for each app

Under **Apps**, add a program and change its buttons. The choices switch by themselves when that app
is in front, and buttons you leave alone work as in all apps.

### Games

Some games do not allow remapping or macros. Add the game under **Apps** and turn remapping off for
it: OpenM68 then stops watching the mouse buttons while the game is in front, and a macro that is
still playing stops. If you do remap in a game, leave the original button unassigned there, because
many games still see it.

To pause remapping everywhere, use the switch at the top of the page or **Remap buttons** in the tray
menu.

### Good to know about remapping

- A shortcut is sent once per click. A single key is held for as long as you hold the button.
- The left and right buttons cannot be remapped.
- How it works is in [docs/remapping.md](docs/remapping.md).

## Download

With Winget, in PowerShell or Terminal:

```powershell
winget install lukgrzeszczuk.OpenM68
```

Or get one of these from the [Releases page](https://github.com/lukgrzeszczuk/openm68/releases):

- **`openm68-VERSION-setup.exe`** (recommended) installs OpenM68 for your Windows account and adds it to
  the Start menu. It needs no administrator rights.
- **`openm68-VERSION-windows-x64.zip`** needs no installing: unzip it into a folder of your choice and
  run `openm68.exe`.

For these downloads, Windows SmartScreen may warn about an unknown publisher: choose **More info**, then **Run anyway**.

**Switching from the zip to the installer:** just run the installer. It keeps your settings and button
choices, and moves "Start with Windows" to the installed copy. Then delete the old folder.

**Removing it:** use **Installed apps** in Windows Settings. It asks whether to keep your data, and
does not change the mouse. If you use the zip, turn off "Start with Windows", choose **Exit** in the
tray menu and delete the folder. Your data is in `%APPDATA%\openm68`.

## Updating

From version 0.3.0, OpenM68 asks once whether it may look for new versions daily. When there is
one, it tells you, and **Update** on the App page downloads it, installs it and restarts the app.
Nothing is installed without that click. **Check now** on the same page works at any time.

The app contacts only GitHub for this and sends nothing about you or your mouse, though GitHub
sees your IP address, as with any download. Updates must be signed by the maintainer, or the app
refuses them. See [docs/updates.md](docs/updates.md).

**Versions 0.1.0 and 0.2.0 cannot update themselves:** run the installer instead, or exit OpenM68 from
its tray icon and unzip the new version over the old folder.

## Using it

Open OpenM68 from the Start menu, or run `openm68.exe`. It opens the settings window and adds an icon to the notification area.
Changes are saved as you make them; there is no Apply button.

`m68ctl.exe` changes the mouse's own settings from the command line, for example `m68ctl status` or
`m68ctl dpi 400,800,1600`. Run it without arguments to see all commands.

`m68rate.exe` checks how many reports per second the mouse really sends, which tells you
whether a polling rate works over wireless. Set the rate with the cable (for example
`m68ctl rate 4000`), unplug it, run `m68rate` and move the mouse in fast circles for 10
seconds. It only counts what Windows receives and changes nothing.

## Building

You only need [Docker](https://www.docker.com/). In PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1 -Test
```

`-ExecutionPolicy Bypass` is only needed if your PowerShell blocks scripts, and applies only to
that one run. The programs are put in `dist\`. The build cross-compiles from Linux with Rust and
MinGW, and `-Test` runs the unit tests, which use a simulated mouse.

`-Installer` also makes the installer; see [docs/installer.md](docs/installer.md).

`tools\licences\Make-Notices.ps1` writes `dist\THIRD-PARTY-LICENSES.txt`, the licences of
every library built into the programs. Releases are built on GitHub when a version tag is
pushed, and then signed by hand; see [docs/updates.md](docs/updates.md).

## Project layout

| Path | Contents |
|---|---|
| `src/protocol.rs` | Message formats; only tested commands can be sent, and values are checked |
| `src/mouse.rs` | Reading and changing settings safely, with tests |
| `src/window.rs`, `ui/` | Settings window ([Slint](https://slint.dev)) |
| `src/tray.rs` | Notification area icon, which also runs the button remapping |
| `src/remap.rs`, `src/hook.rs`, `src/apps.rs` | Button remapping (Windows mouse hook and Raw Input), and the app in front |
| `src/store.rs` | Saving the button choices so that a crash does not damage them |
| `src/update.rs`, `src/updater.rs` | Finding, checking and installing new versions |
| `src/rate.rs`, `src/bin/m68rate.rs` | Report-rate measurement (Windows Raw Input) |
| `src/bin/m68remap.rs` | Desktop test of the button remapping, not part of releases |
| `docs/` | Protocol notes, updates and releases, project plan and design research |
| `tools/` | The installer, and scripts for signing releases, analysis and hardware tests |

## Safety

The mouse firmware also has commands that start a firmware update, change the wireless pairing
or overwrite memory, and it does not check the values it receives. OpenM68 can only send
commands that have been tested on real hardware, checks every value first, and reads every
change back. Please open an issue if something behaves unexpectedly.

## Licence

OpenM68 is available under the [MIT licence](LICENSE). The settings window uses
[Slint](https://slint.dev) under its Royalty-free Licence, which asks for the credit shown on
the App page. Each release includes `THIRD-PARTY-LICENSES.txt` with the licences of all
the libraries built into the programs.
