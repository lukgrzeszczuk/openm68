# Project plan: open-source app for the Cherry Xtrfy M68 Pro

## Goal

A Windows app that supports everything the M68 Pro can realistically do, over the USB
cable and, as far as the receiver allows, over 2.4 GHz wireless.
It will be published as open source on GitHub.

Protocol details and test results are in [protocol.md](protocol.md).

## Where we are

- Version, DPI stages, polling rate, scroll acceleration and battery can be read over the cable.
- The active DPI stage, DPI values, polling rate and scroll acceleration can be changed over the cable.
- The receiver firmware has no path for passing settings to the mouse, so on-mouse
  settings need the cable.
- The test mouse runs firmware 1.10. The firmware studied is 1.17, so each command must
  be tested before the app uses it.

## Features

| Runs on | Feature | Status |
|---|---|---|
| Mouse | Choose the active DPI stage | Tested over cable |
| Mouse | Edit DPI stages, with separate X and Y | Tested over cable; separate X and Y are stored, their effect on movement is unchecked |
| Mouse | Polling rate, 125-8000 Hz | Tested over cable at 500 and 1000 Hz |
| Mouse | Scroll acceleration | Tested over cable |
| Mouse | Battery level | Can be read, but looks wrong on firmware 1.10 (1-2%) |
| Mouse | Two unidentified on/off settings | Commands found, purpose unknown |
| Mouse | Saved button remapping | Doubtful: storage exists, no code found that uses it |
| Mouse | Debounce and lift-off | No command found |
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
- [ ] Polling rates above 1000 Hz
- [x] Scroll acceleration
- [x] Settings survive unplugging, switching to wireless and a power cycle (active DPI stage)
- [ ] Battery reading compared with the mouse's own indicator
- [ ] Identify the two unknown on/off settings
- [ ] Find out whether saved button entries do anything (reads only, until understood)

### 3. App version 1: mouse settings

Design: [design-research.md](design-research.md). Build with `build.ps1` (needs only Docker).

- [x] Device detection and connection status, checked by the user 2026-12-20, including unplugging and replugging
- [x] DPI, polling rate and scroll acceleration, with undo
- [x] Firmware version (battery level left out, see above)
- [x] Automatic backup before the first change, plus restore
- [x] Tray icon, with Start with Windows, checked by the user 2026-12-20
- [ ] Check at 125% and 150% scaling, and with a screen reader
- [ ] Publish the repository and first release on GitHub

### 4. App version 2: PC features

- [ ] Button remapping
- [ ] Macros
- [ ] Profiles that switch with the active app

### 5. App version 3: polish

- [ ] Installer and update checks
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
| Window | Slint; its free licence asks for a visible credit (recheck before publishing) |
| Builds | Docker, so no developer tools are needed on Windows |
| Licence | MIT |

## Open decision: how button remapping works

| Option | Advantage | Drawback |
|---|---|---|
| Standard Windows mouse hook (proposed) | Simple, no driver | Remaps affect every connected mouse |
| Windows driver | Can target only the Cherry | Harder to build, must be signed, more likely to conflict with anti-cheat |

Some games may object to remapping or macros with either option. This must be decided
before phase 4; it does not hold up earlier phases.
