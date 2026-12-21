# Button remapping: hook or driver

Research and prototype, 2026-12-21. The mouse cannot remap buttons itself (see `protocol.md`,
"Button entries"), so the PC has to.

## Recommendation

Use a **Windows mouse hook** (`WH_MOUSE_LL`) in the tray program, together with Raw Input to
tell which mouse was clicked. No driver. Still to be confirmed with real clicks, see below.

| | Hook with Raw Input | Filter driver |
|---|---|---|
| Installing | Nothing extra | Driver installation with administrator rights |
| Signing | Not needed | EV certificate and signing by Microsoft |
| Only the M68 Pro | Yes, in tests with synthetic input | Yes |
| Hides the original button | From normal programs, **not from those using Raw Input** (many games) | From everything |
| If it fails | The button does its normal job | Can crash Windows or stop the mouse |

## What the prototype showed

`m68remap selftest` uses only synthetic input: 100 clicks with the mouse still and 100 during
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

## Rules for the real version

- The hook runs on its own high-priority thread and only looks up the rule; another thread sends
  the keys. Windows can remove a slow hook without telling the program, so the app must notice
  and install it again.
- Install the hook only while there is at least one rule, so nobody else pays for it.
- Send a shortcut's keys down and up at once, and hold only single keys. The first prototype
  held Ctrl+C until the button was released; it was used in its own terminal, which stopped the
  program and left Ctrl down for the whole PC.
- A release always follows what its press did, so no key stays down (`src/remap.rs`, with tests).
- Never remap the left button without another left button.
- Unknown mouse: do nothing.

## Limits to tell users

- Works only while OpenM68 is running.
- Probably not while a program running as administrator is in front (not tested).
- Some games forbid or block remapping and macros. No reliable list was found, so the app should
  warn, and offer an easy way to switch remapping off.

## Still to check

- [x] Real clicks over the receiver (2026-12-21): 6 of 6 events recognised as the M68 Pro without
      waiting, 0.8% of one core
- [ ] Real clicks over the cable: `m68remap watch`
- [ ] A real remap, held keys, and a second mouse left alone: `m68remap run back=ctrl+c`
- [ ] Movement at 8000 Hz with the hook running, compared using `m68rate`
- [ ] A program running as administrator in front

## Building the prototype

It is not part of releases:

```
cargo build --release --features remap --bin m68remap --target x86_64-pc-windows-gnu
```

## Sources

- [LowLevelMouseProc](https://learn.microsoft.com/windows/win32/winmsg/lowlevelmouseproc):
  time limit and silent removal
- [Driver signing requirements](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs)
