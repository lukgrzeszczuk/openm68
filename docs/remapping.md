# Button remapping: hook or driver

Research and prototype, 2026-12-21. The mouse cannot remap buttons itself (see `protocol.md`,
"Button entries"), so the PC has to.

## Recommendation

Use a **Windows mouse hook** (`WH_MOUSE_LL`) in the tray program, together with Raw Input to
tell which mouse was clicked. No driver. Confirmed with real clicks over wireless, and built into
the app on 2026-12-21 (`src/remap.rs`, `src/hook.rs`, the Buttons page).

| | Hook with Raw Input | Filter driver |
|---|---|---|
| Installing | Nothing extra | Driver installation with administrator rights |
| Signing | Not needed | EV certificate and signing by Microsoft |
| Only the M68 Pro | Yes, in tests with synthetic input | Yes |
| Hides the original button | From normal programs, **not from those using Raw Input** (many games) | From everything |
| If it fails | The button does its normal job | Can crash Windows or stop the mouse |

## What the prototype showed

The prototype (commit `a1be936`) used only synthetic input: 100 clicks with the mouse still and 100 during
about 8000 moves per second. Windows 11, four runs.

- **Which mouse:** the hook itself is not told, but Raw Input for the same click normally arrives
  first. In 1-4% of events it did not (two earlier runs). Waiting for it solved that: 1600 of 1600
  events were matched, after waiting at most 0.3 ms. The limit is 20 ms; after that the button
  does its normal job.
- **Hidden clicks still reach Raw Input:** 400 of 400 in every run. A game that reads Raw Input
  sees both the original button and the new keys. The way around it is to leave that button
  unassigned in the game.
- **Cost:** a synthetic move takes about 87 us with the hook and 72 us without. At 8000 Hz there
  are 125 us between reports, so it fits, but the hook runs for every movement.

## Rules the app follows

- The hook runs on its own high-priority thread and only looks up the rule; another thread sends
  the keys. Windows can remove a slow hook without telling the program, so the app
  installs it again when Raw Input reports a click that the hook never saw. That one click does
  its normal job.
- Install the hook only while there is at least one rule, so nobody else pays for it.
- Send a shortcut's keys down and up at once, and hold only single keys. The first prototype
  held Ctrl+C until the button was released; it was used in its own terminal, which stopped the
  program and left Ctrl down for the whole PC.
- A release always follows what its press did, so no key stays down (`src/remap.rs`, with tests).
- The left and right buttons cannot be remapped.
- Unknown mouse: do nothing.

## Limits to tell users

- Works only while OpenM68 is running.
- Probably not while a program running as administrator is in front (not tested).
- Some games forbid or block remapping and macros. No reliable list was found, so the app
  warns, and has an off switch on the Buttons page and in the tray menu.

## Checked (2026-12-21)

- [x] Real clicks over the receiver: 6 of 6 events recognised, 0.8% of one core (prototype)
- [x] A real remap over the receiver, copy and paste (prototype)
- [x] `m68remap`, with synthetic clicks: another mouse is left alone, single keys are held,
      shortcuts are tapped, 100 clicks during about 7000 moves per second, a lost hook is
      replaced, and stopping lets go of held keys
- [x] The Buttons page: presets, recording a shortcut, Esc, and the off switch
- [x] The finished app with the real mouse, checked by the user
- [ ] A real second mouse
- [ ] Movement at 8000 Hz with the hook running, compared using `m68rate`
- [ ] A program running as administrator in front

While the settings window was in front, Windows handled synthetic moves about three times slower
(6,000 instead of about 19,000 per second, sent as fast as possible), also in 0.3.0 without any
remapping. The window library, winit, asks for a Raw Input copy of all input, which the window
never used. The window now switches that off (`stop_raw_input` in `src/system.rs`), and the
difference is gone.

`m68remap` is not part of releases. It needs a Windows desktop, so GitHub does not run it:

```
cargo build --release --features remap --bin m68remap --target x86_64-pc-windows-gnu
```

## Sources

- [LowLevelMouseProc](https://learn.microsoft.com/windows/win32/winmsg/lowlevelmouseproc):
  time limit and silent removal
- [Driver signing requirements](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs)
