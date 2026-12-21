# Cherry Xtrfy M64/M68 Pro USB protocol notes

Derived from static analysis of mouse firmware 1.17, receiver firmware 1.02 and
Cherry's updaters. Firmware and updater binaries are Cherry's and are not included here.

**Status:** over cable, reads `02`, `04`, `06`, `08`, `0D` and `0F` and writes `21`, `22`, `26` and `28` work on the
mouse. `26` stores 500-8000 Hz; the real rate above 1000 Hz over wireless is not yet measured. No other write has been
tested. The test mouse was updated from firmware 1.10 to 1.17 on 2026-12-20 (with Cherry's updater), so it now
matches the analysed version.

## Transport

| Device | USB ID | Source |
|---|---|---|
| 8K receiver | `046A:0331` | observed |
| Mouse over cable | `046A:0335` | observed (`MI_02` is the configuration interface) |

Use the HID interface with top-level usage page `0x0001`, usage `0x0000`
(`MI_03` on the receiver). Reports are 64 bytes with no report ID, so Windows
buffers are 65 bytes with a leading `0x00`. Byte 0 of the report is the command,
and replies repeat it. Multi-byte values are little-endian.

The mouse replies only to commands `0x02`-`0x1E`, except `0x0A` and `0x0B`.
Write commands get no reply, so confirm them with the matching read.

## Read commands (mouse firmware)

Offsets are within the 64-byte report.

| Cmd | Meaning | Reply |
|---|---|---|
| `02` | Firmware version | bytes 1-3 (`1,1,7` = V1.17) |
| `04` | DPI stages | 1: count, 2: active stage (from 0), from 3: X,Y `u16` pairs |
| `06` | Polling rate | `u16` Hz at 1 |
| `07` | MotionSync (see "On/off options") | 0/1 at 1 |
| `08` | Scroll acceleration | 0/1 at 1 |
| `09` | Unused option (see "On/off options") | 0/1 at 1 |
| `0D` | Stored button entries (see below) | request: index at 1, count at 2 (1-3); reply: 8 bytes each from 1 |
| `0F` | Battery percentage | 1 |

## Write commands (mouse firmware)

| Cmd | Meaning | Payload |
|---|---|---|
| `21` | DPI stages | count (1-8), then X,Y `u16` pairs from byte 2 |
| `22` | Active DPI stage | index |
| `26` | Polling rate | `u16` Hz |
| `27` | MotionSync | 0/1 |
| `28` | Scroll acceleration | 0/1 |
| `29` | Unused option (see `09`) | 0/1 |
| `2A` | Stored button entries (see below) | index at 1, count at 2 (1-3), 8 bytes each from 3 |

Settings are saved to flash after a short delay. The firmware does **not**
validate these values properly, so software must:

- allow only 125, 250, 500, 1000, 2000, 4000 and 8000 Hz
- never send a DPI count of 0 (later used as a divisor)
- keep DPI within the sensor's range (26000 maximum)
- keep button index + count at or below 9 (and count at 1-3); beyond that overwrites other memory

## Receiver (from static analysis)

The receiver has two chips: a Nuvoton M480-series chip for USB and a Nordic chip for radio.
They exchange 9-byte messages. Towards the radio chip these carry one command byte, and
the code examined only sends status requests that the receiver generates itself.

The USB command handler acts on `10`, `20`, `DF` and `F0`-`F6`. Any other command gets a
generic acknowledgement (`<command> 01`) and nothing is sent to the mouse. **Settings
therefore cannot be read or changed through the receiver with the firmware examined**
(USB chip 1.07, radio chip 1.02). The versions installed on the test receiver are unknown,
so an older build could in theory differ.

- A reply to `02` from the receiver is this generic acknowledgement, not a version.
- `F0` is what Cherry's updater uses to read both receiver chip versions. Not tested.
- The mouse's own `40` pass-through is not reachable this way.
- The mouse does accept commands over the radio (packet type `0xEC`), and the radio chip
  can send them (its USB command `40`). The radio chip's USB port is not used in the 8K
  receiver, though. See [wireless-research.md](wireless-research.md).

## Never send

| Cmd | Reason |
|---|---|
| `20` | Enters firmware update mode |
| `0B` | Copies a caller-supplied length without a bounds check |
| `0A`, `0C` | Unfinished code with no useful effect |
| `11` | Changes the wireless pairing addresses |
| `25` | Appears to reset or restart; not understood |
| `20`, `DF`, `F1`-`F6` on the receiver | Update, flash access or not understood |

## Button entries

Static analysis of firmware 1.17, done 2026-12-20:

- Both commands go through one function (`0x47e4`) that copies to or from 9 entries of
  8 bytes. They sit at offset `0x3f + 8 × index` in the settings block at `0x200005e0`.
  The count is capped at 3, but the index is not checked, so index + count must stay at
  or below 9.
- The defaults clear two flag bits in byte 0 and bytes 2-7 of each entry. Byte 1 is
  not set, so the meaning of the fields is unknown.
- When a `2A` write reaches the last entry (index + count > 8), the firmware posts
  event 11, "save settings". That event's handler (`0xb182`) writes the whole 140-byte
  settings block to flash at `0x5a000`. Writing the entries in three groups (0-2, 3-5,
  6-8) therefore ends with a save.
- **No other code reads the entries.** The only code that touches them is the copy
  function, the defaults and the save, so storing an entry would change nothing.
  **Onboard button remapping is not implemented in firmware 1.17.** The entries look
  like storage reserved for Cherry's own software.
- The mouse and the receiver both declare keyboard (report IDs 2 and 3) and
  consumer-control HID collections, and Windows lists them. Nothing found so far
  connects these to the button entries.

On the test mouse (firmware 1.10), `0D` returns all zeros for all 9 entries. That
matches the defaults, or the command may be missing in that version: the two cannot be told apart.

Remapping therefore has to happen on the PC (see "Open decision: how button remapping
works" in `plan.md`).

## On/off options

From firmware 1.17 (command table at `0xa2d4`; settings block at `0x200005e0`). The mouse
uses a PixArt PAW3395 sensor; "bank" is the sensor's register page, chosen with register `0x7F`.

| Offset | Read / write | Meaning | Evidence |
|---|---|---|---|
| `+0x30` | `08` / `28` | Scroll acceleration | Tested earlier |
| `+0x31` | none | Lift-off distance: 0 = 1 mm, 1 = 2 mm | Toggled by an on-device button event (`0x4890`); written to sensor bank `0x0C` register `0x4E` as `0x08` or `0x0A` (`0x9f48`). No USB command. |
| `+0x34` | `07` / `27` | **MotionSync**, default on | `27` and the on-device toggle (event `0x47`, `0x4968`) both call `0x478c`, which writes sensor bank `0x0D` register `0x48` as `0xDD` (on) or `0xDC` (off) via `0xa15e`; the sensor start-up code (`0x8cd2`) applies it too. The mouse's on/off button combinations are MotionSync and lift-off distance (TechPowerUp review), and lift-off is `+0x31`, so this is MotionSync. The name is inferred, not confirmed by Cherry. |
| `+0x35` | `09` / `29` | Unused, default on | Only the command handler, the load check (`0x42be`, keeps bit 0) and the defaults (`0x464a`) touch it. |
| `+0x38` | none | Debounce (8, 11, 14, 17) | Cycled by the DT switch position (`0x48e4`). |

Event `0x48`, next to the two toggles, restores the defaults (`0x44c0`) and saves them.

## Open questions
- **Debounce** and **lift-off distance** are saved on the mouse, but have no USB command:
  only the mouse itself can change them.

## Hardware log

| Date | Device | Request | Reply |
|---|---|---|---|
| 2026-12-20 | Receiver `046A:0331` | `02` | `02 01 00 00` (generic acknowledgement, not a version) |
| 2026-12-20 | Mouse `046A:0335` | `02` | `02 01 01 00` (V1.10) |
| 2026-12-20 | Mouse `046A:0335` | `04` | 8 stages: 400, 800, 1200, 1600, 3200, 4000, 7200, 26000; active index 1 |
| 2026-12-20 | Mouse `046A:0335` | `06` | 1000 Hz |
| 2026-12-20 | Mouse `046A:0335` | `08` | 0 (off) |
| 2026-12-20 | Mouse `046A:0335` | `0F` | 2 on first read, shortly after connecting; accuracy unconfirmed |
| 2026-12-20 | Mouse `046A:0335` | `22 02`, then `22 01` | no reply; `04` showed index 2 (1200), then index 1 (800); `02`, `04`, `06`, `08` replies unchanged afterwards |
| 2026-12-20 | Mouse `046A:0335` | `0F` | 1 on a later read while still on cable, so the battery reading is not yet trusted |
| 2026-12-20 | Mouse `046A:0335` | `28 01`, then `28 00` | `08` showed 1, then 0 |
| 2026-12-20 | Mouse `046A:0335` | `26` with 500, then 1000 Hz | `06` showed 500, then 1000 |
| 2026-12-20 | Mouse `046A:0335` | `21` with stage 3 at 1250, then 1200 | `04` showed the change, then the original table |
| 2026-12-20 | Mouse `046A:0335` | `0F` | still 1 after more time on the cable |
| 2026-12-20 | Mouse `046A:0335` | `22 04`, then cable removed, wireless use and a power cycle | user reported the faster pointer throughout; `04` still showed index 4 (3200) when reconnected; reset to index 1 |
| 2026-12-20 | Mouse `046A:0335` | `0F` | 2 after that wireless use and power cycle, so the value is probably not a true percentage on firmware 1.10 |
| 2026-12-20 | Receiver `046A:0331`, mouse off cable | `04`, `06`, `40 00 06` | only `<command> 01`, no settings data |
| 2026-12-20 | Receiver `046A:0331`, mouse off cable | `22 04`, `40 00 22 04` | only `<command> 01`; user reported no change in pointer speed |
| 2026-12-20 | Mouse `046A:0335` | `0D 00 03`, `0D 03 03`, `0D 06 03` | all 9 entries `00 00 00 00 00 00 00 00` (`tools/probe/Read-Buttons.ps1`) |
| 2026-12-20 | Receiver `046A:0331` | `F0` | `F0 01 00 05 00 00 00 00`: USB chip 1.05, radio chip version not reported |
| 2026-12-20 | Receiver | Cherry's receiver updater (ver 1.07.02) | "Upgrade completed"; `F0` then `F0 01 00 07 66 00 00 00`: USB chip 1.07, radio chip 102 (1.02) |
| 2026-12-20 | Mouse `046A:0335` | Cherry's mouse updater (1.10 → 1.17) | "Update completed"; `02` reports 1.17; DPI stages, active stage, 500 Hz and scroll acceleration kept |
| 2026-12-20 | Mouse, firmware 1.17 | `0F` | 97 (`0F 61`), twice; plausible after hours on the cable, unlike 1-2 on 1.10 |
| 2026-12-21 | Mouse 1.17 via receiver 1.07/1.02 | `26` 8000 Hz set over cable, then wireless, `m68rate` | best second 7432 reports, typical 6950, 69,230 in about 11 s: 8000 Hz works wirelessly (the mouse skips reports when the sensor has no new movement). A background window got only about 140/s: Windows 11 limits background raw input. |
| 2026-12-21 | Same, 4000 Hz | `m68rate` | 3998, 4000, 3984, 3991 per second while moving; 124-137 per second during the 3 s the window lost focus, which confirms the background limit. 4000 Hz works wirelessly. |
| 2026-12-21 | Same, 2000 Hz | `m68rate` | 1957-2004 per second for 10 s. 2000 Hz works wirelessly. |
| 2026-12-21 | Same, 1000 Hz | `m68rate` | 970-1001 per second for 10 s. 1000 Hz works wirelessly. |
| 2026-12-21 | Same, 8000 Hz, cable connected | `m68rate` | 999-1001 per second, all through the cable device (`046A:0335`): **over the cable the mouse reports at most 1000 Hz**, whatever is set. Rates above 1000 Hz apply only over the receiver. (An earlier run meant to test this went through the receiver at about 7600/s because the cable had come loose.) |
| 2026-12-21 | Mouse, firmware 1.17 | `07`, `08`, `09` | 1, 0, 1 (`tools/probe/Read-Options.ps1`) |
| 2026-12-21 | Mouse, firmware 1.17 | `27 00`, then `27 01` | `07` read 0, then 1; repeated with `m68ctl motion-sync off/on` |
| 2026-12-20 | Mouse, firmware 1.17 | `26` with 2000, 4000, 8000, then 500 Hz | `06` showed each value; restored to 500 |
