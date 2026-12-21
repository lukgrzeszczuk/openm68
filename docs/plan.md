# Project plan: open-source app for the Cherry Xtrfy M68 Pro

## Goal

A Windows app that supports everything the M68 Pro can realistically do, over the USB
cable and, as far as the receiver allows, over 2.4 GHz wireless.
It will be published as open source on GitHub.

Protocol details and test results are in [protocol.md](protocol.md).

## Where we are

- Version, DPI stages, polling rate, scroll acceleration, MotionSync and battery can be read
  over the cable.
- The active DPI stage, DPI values, polling rate, scroll acceleration and MotionSync can be
  changed over the cable.
- The 8K receiver gives the PC no path to the mouse, so on-mouse settings and the battery
  level need the cable (see [wireless-research.md](wireless-research.md)).
- The test mouse and receiver were updated to Cherry's latest firmware on 2026-12-20
  (mouse 1.17, receiver 1.07/1.02), the version the analysis is based on.
- Version 0.1.0 is released (2026-12-20). Version 0.2.0 is released (2026-12-21): battery level,
  MotionSync, polling rates up to 8000 Hz and `m68rate`.
- Updates from inside the app are built and tested locally (2026-12-21), for version 0.3.0. See
  [updates.md](updates.md).
- Version 0.3.0 is released and signed (2026-12-21). It is the first version that can update itself.
- Version 0.4.0 is released and signed (2026-12-21): button remapping, and a fix for slower mouse input while
  the window is in front.
- Version 0.5.0 is released and signed (2026-12-21): different button choices for each app.
- Version 0.6.0 is released and signed (2026-12-21): macros, and safer saving of the button choices.
- Version 0.7.0 is released and signed (2026-12-21): the installer.

## Next steps (agreed 2026-12-20)

1. **Wireless research** (done 2026-12-20, see [wireless-research.md](wireless-research.md)).
   The mouse accepts settings over the radio, but the 8K receiver does not pass them on, and
   its radio firmware is signed. Still to do: ask Cherry support about forwarding in the 8K
   receiver and whether a 4K receiver is sold; if one is, support it.
2. **Battery level in the app** (done 2026-12-21, in 0.2.0). The window shows it next to
   the connection while the cable is in, and the last reading otherwise. The tray reads it once
   a minute while the cable is in and the window is closed, and shows it in its tooltip. On
   firmware before 1.17 it is hidden and the App page suggests updating.
3. **Polling rates above 1000 Hz** (done 2026-12-21, in 0.2.0). `m68rate` counts each
   mouse's reports through Windows Raw Input. Over the 8K receiver 1000, 2000, 4000 and
   8000 Hz all reach their rate (8000 Hz: about 7,000-7,800 per second). Over the cable the
   mouse reports at most 1000 Hz whatever is set. The window now offers all rates, with a
   note that above 1000 Hz works only wirelessly. Windows 11 limits background programs to
   about 125 reports per second, so `m68rate` must stay in front while it counts.
4. **The two unknown settings (`07` and `09`)** (done 2026-12-21, in 0.2.0). `07` is
   MotionSync, the same setting as the mouse's own button combination; it is now a switch in
   the app and `m68ctl motion-sync on|off`. `09` is stored but no firmware code uses it, so it
   is left alone. The lift-off distance turned out to have no USB command (button combination
   only). See `protocol.md`, "On/off options".
5. **Version 2: remapping and macros on the PC.** The mouse cannot do this itself (see
   `protocol.md`, "Button entries"). Remapping with a mouse hook is built (2026-12-21),
   for 0.4.0; see [remapping.md](remapping.md). Choices for each app followed, for 0.5.0. Macros followed, for 0.6.0.

## Features

| Runs on | Feature | Status |
|---|---|---|
| Mouse | Choose the active DPI stage | Tested over cable |
| Mouse | Edit DPI stages, with separate X and Y | Tested over cable; separate X and Y are stored, their effect on movement is unchecked |
| Mouse | Polling rate, 125-8000 Hz | In the app. 1000-8000 Hz measured over the receiver; the cable is limited to 1000 Hz |
| Mouse | Scroll acceleration | Tested over cable |
| Mouse | Battery level | In the app (window and tray). Over the cable only; wrong on firmware 1.10 (1-2%), believable on 1.17 (97%) |
| Mouse | MotionSync | In the app; tested over cable (off and back on) |
| Mouse | Option `09` | Stored, but unused by firmware 1.17; not offered |
| Mouse | Saved button remapping | Not implemented in firmware 1.17: the entries are stored and saved, but no code uses them |
| Mouse | Debounce and lift-off (1/2 mm) | No USB command; changed only on the mouse (switch position DT, button combination) |
| PC | Button remapping | In the app (wheel button, Back and Forward), also over wireless |
| PC | Macros | In the app from 0.6.0, also over wireless |
| PC | Automatic per-app profiles | In the app for the buttons, from 0.5.0. On-mouse settings could change only while on the cable |

PC features work only while the app is running.

## Phases

### 1. Wireless investigation (done 2026-12-20)

- [x] Study the receiver firmware and updater for a way to pass commands to the mouse.
- [x] If one is found, try it with harmless reads only. None was found, so nothing was sent.
- [x] Record the result in `protocol.md`.
- [x] Confirm on the real receiver: reads returned no data and a DPI change had no effect.

**Result:** on-mouse settings are changed over the cable. They are saved on the mouse, so
they still apply over wireless; phase 2 confirmed this for the active DPI stage. PC features work either way.

### 2. Test the remaining settings

Change each one, read it back, and restore the original value.

- [x] DPI stage values
- [x] Polling rate (500 and 1000 Hz)
- [x] Polling rates above 1000 Hz (measured with `m68rate`, wireless only)
- [x] Scroll acceleration
- [x] Settings survive unplugging, switching to wireless and a power cycle (active DPI stage)
- [ ] Battery reading compared with the mouse's own indicator
- [x] Identify the two unknown on/off settings
- [x] Find out whether saved button entries do anything (2026-12-20). Firmware 1.17 stores
      and saves them, but no code uses them, and the test mouse returns zeros. Details in
      `protocol.md`, "Button entries". Remapping must therefore be done on the PC.

### 3. App version 1: mouse settings

Design: [design-research.md](design-research.md). Build with `build.ps1` (needs only Docker).

- [x] Device detection and connection status, checked by the user 2026-12-20, including unplugging and replugging
- [x] DPI, polling rate and scroll acceleration, with undo
- [x] Firmware version (battery level left out, see above)
- [x] Automatic backup before the first change, plus restore
- [x] Tray icon, with Start with Windows, checked by the user 2026-12-20
- [x] Check at 125% and 150% scaling, and with a screen reader (2026-12-20, using Slint's
      scale factor and Windows UI Automation). Every control has a spoken name, and Tab
      reaches them all. Slint does not report radio buttons and switches as focusable to
      screen readers; that is a Slint limitation.
- [x] Publish the repository on GitHub (2026-12-20)
- [x] Decide how releases work for version 1 (see "Releases and updates" below)
- [x] First release on GitHub, with third-party licence notices (v0.1.0, 2026-12-20)

### 4. App version 2: PC features

- [x] Button remapping: wheel button, Back and Forward (2026-12-21, for 0.4.0)
- [x] Macros (2026-12-21, for 0.6.0)
- [x] Button choices that switch with the app in front (2026-12-21, for 0.5.0)

### 5. App version 3: polish

- [x] Updates from inside the app (2026-12-21, for 0.3.0; see [updates.md](updates.md))
- [x] Installer (2026-12-21, for 0.7.0; see [installer.md](installer.md))
- [ ] Winget listing. The files for 0.7.0 are ready (2026-12-21) but not submitted; see [winget.md](winget.md)
- [ ] Code signing (see "Releases and updates")
- [ ] M64 Pro support, if someone with that mouse can test it

## Safety rules

- The app sends only commands on an allowlist. Commands under "Never send" in
  `protocol.md` are blocked.
- Values are checked before sending, because the firmware does not check them properly.
- Every change is read back to confirm it.
- No custom firmware: a mistake could permanently break the mouse.
- Cherry's firmware and updater files are never committed or redistributed.

## Technical choices

| Topic | Choice |
|---|---|
| App | Rust, with a small tray program and a separate settings window, to stay light |
| Window | Slint, under its Royalty-free Licence 2.0, which asks for the AboutSlint credit on an About screen (on the App page) |
| Updates | One click in the app, from GitHub releases signed with a key kept off GitHub |
| Builds | Docker, so no developer tools are needed on Windows |
| Licence | MIT |

## Decided: how button remapping works (2026-12-21)

| Option | Advantage | Drawback |
|---|---|---|
| Standard Windows mouse hook (chosen, see [remapping.md](remapping.md)) | Simple, no driver; can be limited to the Cherry with Raw Input | Programs that use Raw Input, such as many games, still see the original button |
| Windows driver | Can target only the Cherry | Harder to build, must be signed, more likely to conflict with anti-cheat |

Some games may object to remapping or macros with either option, so there is an off switch.

Doing it on the mouse instead is not an option: the firmware does not act on its stored
button entries (see `protocol.md`, "Button entries").

## Releases and updates

### Decided for version 1 (2026-12-20)

- **Version numbers.** One version for the app and `m68ctl`, taken from `Cargo.toml`,
  with a matching `vX.Y.Z` git tag. Until 1.0, the middle number goes up for new
  features and the last for fixes.
- **How a release is built.** Pushing a version tag runs
  `.github/workflows/release.yml`. It checks that the tag matches `Cargo.toml`, runs the
  tests, builds both programs on GitHub, lists the third-party licences
  (`tools/licences/`), and creates a **draft** release with a zip and `SHA256SUMS.txt`.
  The draft is checked and then published by hand on GitHub. The release text comes
  from `docs/release-notes.md`, updated for each release.
- **What people download.** A zip with the programs (`openm68.exe`, `m68ctl.exe` and,
  from 0.2.0, `m68rate.exe`), `LICENSE` and `THIRD-PARTY-LICENSES.txt`. No installer.
- **Code signing.** None yet; the README and release notes explain the SmartScreen
  warning.
- **Updates.** No check in the app in 0.1.0 and 0.2.0. Replaced by the decision below.

### Decided for 0.3.0 (2026-12-21)

- **Updates.** OpenM68 asks once whether it may look for new versions daily, tells the user
  about them, and installs one after a click on Update. The other options were:

  | Option | Why not |
  |---|---|
  | Notify only | Little less code, but people still exit the app, download and unzip by hand |
  | Fully automatic | A bad release would reach everyone before it can be stopped |
  | Winget only | Does not tell people in the app; can still be added |

- **Signed updates.** The app accepts only releases signed with a private key that stays on the
  maintainer's PC, so control of the GitHub account is not enough to push an update.
- **First version with it.** 0.2.0 cannot update itself, so its users install 0.3.0 by hand. The
  release notes for 0.3.0 must say so, and describe updating from the app from then on.

How it works, the signing key and the release steps are in [updates.md](updates.md).

### Still open, for later versions

- **Code signing.** Unsigned programs trigger Windows SmartScreen warnings. SignPath was checked and
  is not possible yet (see below). A paid certificate is the other option.
- **Winget listing.** Winget would accept OpenM68 unsigned. The installer it needs is built
  (2026-12-21) and is part of 0.7.0; see [installer.md](installer.md).
- **Compatibility.** Newer versions must keep reading the settings backup
  (`original-settings.txt`) and other files in the data folder written by older ones.

### Checked: free signing by SignPath (2026-12-21)

Sources: [conditions](https://signpath.org/terms.html) and [application form](https://signpath.org/apply).
Signing is free for accepted projects, and Windows then shows SignPath Foundation as the publisher.
**Do not apply yet.** Two conditions stand in the way:

- **Reputation.** The form requires proof that the project is widely used or trusted. OpenM68 has been
  public since 2026-12-20 and has almost no users.
- **Licences.** Every component needs an OSI-approved licence "without commercial dual-licensing".
  We use Slint under its Royalty-free Licence, which is not one. Slint is also offered under GPLv3 (our
  own code could stay MIT, but the programs would have to follow the GPL), and is sold commercially
  too, so ask SignPath whether GPLv3 would be enough.

Also needed: a "Code signing policy" section with SignPath's wording, a privacy statement, two-factor
login on GitHub and SignPath, the same product name and version in every program, and approval of each
release by hand. Unknown: whether SignPath supports repositories with SHA-256 object IDs, like ours.

### Checked: Winget (2026-12-21)

Sources: [policies](https://learn.microsoft.com/en-us/windows/package-manager/package/windows-package-manager-policies),
[validation](https://github.com/microsoft/winget-pkgs/blob/master/doc/Validation.md) and the
[source for portable apps](https://github.com/microsoft/winget-cli/blob/master/src/AppInstallerCLICore/PortableInstaller.cpp).

- No rule was found that asks for code signing (except for MSIX) or for a minimum number of users.
  Every package is scanned by several antivirus programs, and one that is flagged is refused.
- A listing is a pull request to `microsoft/winget-pkgs` from the maintainer's GitHub account, with
  Microsoft's contributor agreement. Each new version needs another one. Several new packages in
  December 2026 were merged within a day.

Winget could install today's zip as a "portable" app, but that fits OpenM68 badly:

- Winget makes no Start menu shortcut for portable apps; people would have to type `openm68`.
- The zip's folder has the version in its name, and Winget replaces that folder when it upgrades.
  "Start with Windows" would then point to a program that is gone.
- Winget may start the app through a symbolic link. The app would then probably take the folder of the
  link for its own, and an update from inside the app would put its files there. Not tested.
- Winget does not notice updates made inside the app. `RequireExplicitUpgrade` leaves such apps out of
  `winget upgrade --all`.

**Decided:** a small installer for the current user, described in [installer.md](installer.md). Once a
release contains it, submit that installer to Winget. The zip stays available.
