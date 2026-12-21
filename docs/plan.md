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
- Version 0.1.0 is released (2026-12-20). Version 0.2.0 is prepared (2026-12-21): battery level,
  MotionSync, polling rates up to 8000 Hz and `m68rate`.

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
   `protocol.md`, "Button entries"), so first decide between a mouse hook and a driver.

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
| PC | Button remapping | Feasible, also over wireless |
| PC | Macros | Feasible, also over wireless |
| PC | Automatic per-app profiles | Feasible; on-mouse settings change only while on the cable |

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
- [ ] Identify the two unknown on/off settings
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

- [ ] Button remapping
- [ ] Macros
- [ ] Profiles that switch with the active app

### 5. App version 3: polish

- [ ] Update checks, code signing and perhaps an installer (see "Releases and updates")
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
| Builds | Docker, so no developer tools are needed on Windows |
| Licence | MIT |

## Open decision: how button remapping works

| Option | Advantage | Drawback |
|---|---|---|
| Standard Windows mouse hook (proposed) | Simple, no driver | Remaps affect every connected mouse |
| Windows driver | Can target only the Cherry | Harder to build, must be signed, more likely to conflict with anti-cheat |

Some games may object to remapping or macros with either option. This must be decided
before phase 4; it does not hold up earlier phases.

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
- **Updates.** No check in the app. People can use GitHub "Watch → Custom → Releases".

To release: update the version in `Cargo.toml` (and `Cargo.lock` with a build),
update `docs/release-notes.md`, commit, then push a tag such as `v0.2.0`.

### Still open, for later versions

- **Code signing.** Unsigned programs trigger Windows SmartScreen warnings. Options
  to check: free signing for open-source projects (for example SignPath), or a
  paid certificate.
- **Installer or winget listing.**
- **How users learn about updates.** Options:

  | Option | Advantage | Drawback |
  |---|---|---|
  | No check in the app; GitHub "Watch → Releases" only | Lightest, no network use | Most users never hear of updates |
  | Optional check that only notifies (off until turned on, or asked once) | Light; the user decides | Contacts GitHub, so it must say so clearly |
  | Automatic download and install | Easiest for users | More code, more risk; needs signing to be trusted |

- **Installing an update.** The tray program must exit before its file can be
  replaced, and "Start with Windows" points at the program's path, so moving or
  renaming it breaks that setting.
- **Compatibility.** Newer versions must keep reading the settings backup
  (`original-settings.txt`) and other files in the data folder written by older ones.
