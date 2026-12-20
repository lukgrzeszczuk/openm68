# Wireless settings and battery level: research

Date: 2026-12-20. Static analysis of mouse firmware 1.17 and receiver firmware 1.02 (radio
chip) and 1.07 (USB chip), plus a web search. Firmware is Cherry's and is not included here.

## Question

Can OpenM68 change settings and show the battery level while the mouse is used wirelessly,
without the USB cable?

## Short answer

**Not with the 8K receiver and Cherry's current firmware.** But the mouse is ready for it:
Cherry built a wireless settings path that the 8K receiver simply does not expose to the PC.

- The **mouse** accepts every settings command over the radio (a packet of type `0xEC`
  carries a normal 64-byte command), including battery (`0F`).
- The receiver's **radio chip** (an nRF52840) has a command, `40`, that forwards a
  command to the mouse that way, and `19` to read the mouse's reply. It takes these
  commands only through **its own USB port**.
- In the **8K receiver**, the PC talks to a second chip (Nuvoton M480) instead, which owns
  the USB connection. That chip passes mouse movement through, but none of the
  forwarding commands. The radio chip's USB port is not used.
- The radio chip's firmware is **signed** by Cherry, so it cannot be modified.

## Findings

### Mouse (firmware 1.17)

| What | Where | Finding |
|---|---|---|
| Settings over the radio | `0x5570`, case `0xEC` at `0x56e0` | A received packet of type `0xEC`, addressed to this mouse, is copied (64 bytes) into the same command handler that USB uses. |
| Radio packet types | `0x5570` | Types `0xE0`-`0xEF`: `E1`, `E3`, `E4`, `E8`, `EA`, `EB`, `EC` are handled. |
| Battery | `0x3e3c` | `0F` returns an internal value halved. The mouse does **not** send it to the receiver on its own: it is only used for the LED and power saving. |
| Battery change | `0x3dfc` | When the level changes, event `0x4E` updates the LED colour, nothing else. |

### Receiver radio chip (nRF52840, firmware 1.02)

- Its USB HID class (`app_usbd`, handler `0x3448`) understands the mouse's command set, plus:
  - `40`: when connected, send the request to the mouse as an `0xEC` packet (`0x3570` → `0x1d42`).
  - `19`: read data the mouse sent back.
- This is the **only** code that sends arbitrary data to the mouse. Everything else it
  sends answers packets from the mouse.
- Its update package carries a 64-byte signature (Nordic secure DFU), so a changed
  image would be rejected.
- The image is named `Wireless4kDongle`, which suggests it is shared with a 4K receiver in
  which this chip **is** the USB device. With such a receiver, commands `40` and `19` should
  be reachable from the PC.

### Receiver USB chip (Nuvoton M480, firmware 1.07, the 8K receiver's USB device)

- Handles `10` (prints an "Answer key", a pairing value), `20`, `DF` and `F0`-`F6` (update,
  flash and two internal settings). Every other command gets a generic reply and goes
  nowhere. This matches the live test, where `04`, `06`, `22` and `40` had no effect.
- Uses only its high-speed USB device controller and SPI to the radio chip. It never acts
  as a USB host, so it cannot reach the radio chip's USB commands either.
- Its update is scrambled but not signed, so in theory it could be changed. That alone
  would not help: the radio chip accepts forwarding requests only over its own USB.

### Web search

- Cherry offers no configuration software for the M64/M68 Pro. The battery can be checked
  on the mouse: hold both side buttons and the left button for 3 seconds, and the LED colour
  shows the level in four steps (0-25, 25-50, 50-75, 75-100%).
- Cherry's update notes for mouse firmware 1.17 list "2K polling rate step added", minor
  fixes and Linux fixes. Nothing about battery.
- Most listings ship the M68 Pro with an 8K dongle. Cherry Americas' listing says 4K
  dongle. Whether a separate 4K receiver exists and can be bought is unconfirmed.

## Options

| Option | Wireless settings | Battery level | Effort and risk |
|---|---|---|---|
| A. Update the mouse to firmware 1.17 with Cherry's own updater | No | Maybe correct over the cable (1.10 reports 1-2%) | Small; official tool. The app must be retested on 1.17. Adds 2000 Hz. |
| B. Ask Cherry to make the 8K receiver forward commands `40`/`19` | Yes, if they do it | Yes | Small for us, outcome out of our hands. Their radio chip and mouse already support it. |
| C. Support a 4K receiver, if one exists and can be bought | Yes, through `40` and `19` | Yes | Medium: commands are known from analysis, but need that receiver to test. |
| D. Change the 8K receiver's firmware | No | No | Not possible: the radio chip only takes forwarding over its own USB, and its firmware is signed. |
| E. Our own receiver: open firmware on a Nordic nRF52840 USB dongle (about €10-15) that speaks the mouse's radio protocol | Yes | Yes | Large research project: radio addresses, channel hopping, pairing and packet formats must be worked out from the mouse firmware. Risk to the mouse: pairing changes (command `11`) must be undoable. It would replace the 8K receiver while in use. |

Showing the last battery level read over the cable is not useful: the mouse is charging
whenever the cable is in.

## Result of step 1 (2026-12-20)

Receiver updated to USB chip 1.07 / radio chip 1.02 and mouse to 1.17 with Cherry's
updaters. Settings were kept. Over the cable, `0F` now reports 97%, a believable value
(1.10 reported 1-2%), so OpenM68 can show the battery level while the cable is connected.
The mouse stores 2000, 4000 and 8000 Hz. Wireless settings remain impossible with the 8K
receiver, as the analysis predicted.

## Recommendation

1. **Now:** update the mouse (and receiver, as Cherry instructs) to the latest official
   firmware, then check whether `0F` reports a believable battery level over the cable
   and whether 2000 Hz works. This is needed anyway, since the app was written against
   1.17. The user decides whether to update.
2. **Ask Cherry support** whether the 8K receiver will forward commands to the mouse, as
   their radio firmware already can, and whether a 4K receiver is sold separately.
3. **If a 4K receiver is available**, add wireless support through it (option C).
4. **Option E** only as a separate, long-term research project if 2 and 3 lead nowhere.
