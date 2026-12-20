# OpenM68: design research and recommendation

Researched 2026-12-20. **[J]** marks our own judgement. **[S]** marks a source seen only as a search extract.

## Key findings

**Comparable software**
- Weight annoys people most. Users report Razer Synapse idling at [600-800 MB](https://insider.razer.com/razer-synapse-4-55/subject-technical-feedback-architecture-proposal-excessive-memory-consumption-in-razer-synapse-recommended-optimizations-92820) and resent its [login and persistent background programs](https://insider.razer.com/general-discussion-6/never-buying-razer-again-synapse-is-invasive-get-off-my-computer-53658).
- PC Gamer wants a quick utility whose settings live on the mouse. It measured Razer at 712 MB, Logitech at 230 MB and Pulsar's web app at 159 MB [[S]](https://www.pcgamer.com/hardware/gaming-mice/gaming-mouse-software-should-stay-out-of-your-way-and-its-the-smaller-manufacturers-that-seem-to-have-received-that-memo/).
- Logitech's Onboard Memory Manager offers nearly the same options as G HUB for far less RAM [[S]](https://techpowerup.com/review/logitech-g-pro-x-superlight-2/7.html).
- Glorious Core is functional but heavy [[S]](https://techpowerup.com/review/glorious-model-o-2-wireless/6.html). SteelSeries GG is criticised for [promotions and extras](https://www.guru3d.com/review/steelseries-arctis-nova-pro-headset-review/page-6/).
- Lamzu's web tool needs a Chromium-based browser [[S]](https://www.techpowerup.com/review/lamzu-maya-x/7.html).
- Piper is praised as [simple](https://itsfoss.com/piper-configure-gaming-mouse-linux). Solaar also [blocks changes to disconnected devices](https://pwr-solaar.github.io/Solaar/usage). Polychromatic's tray shows a dialog when an action fails [[S]](https://github.com/lah7/polychromatic/releases).

**Windows guidance**
- Apply settings immediately, group them, and [explain disabled controls](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings).
- Top navigation suits [five or fewer sections](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/navigationview).
- Use a number box for exact values; [sliders suit relative ones](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/slider).
- Use inline bars for lasting states, with [text as well as colour](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/infobar).
- Tray: left-click opens the most useful window, right-click opens a menu with the [default in bold](https://learn.microsoft.com/en-us/windows/win32/uxguide/winenv-notification) (Windows 7-era guidance).

**Interaction and accessibility**
- Toggles should [act at once, without Save](https://www.nngroup.com/articles/toggle-switch-guidelines/). Prefer undo, and [keep confirmations rare](https://www.nngroup.com/articles/user-mistakes/).
- Empty states should [say what is happening and what to do next](https://www.nngroup.com/articles/empty-state-interface-design/).
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/): text contrast 4.5:1, control contrast 3:1, full keyboard use, visible focus, never colour alone. [Targets at least 24 px](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html); [status changes announced](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html).

## Recommended design [J]

One calm window, **680 x 560** (minimum 560 x 480, scrolls when smaller), with everything for version 1 on one page.

- **Header:** top tabs, with connection status at the right. Version 1 has **Mouse** and **App**. Version 2 inserts **Buttons**, **Macros** and **Profiles** between them, making five. Do not show "coming soon" tabs.
- **DPI:** a 4 x 2 grid of tiles, each with a "use this stage" radio, number field and remove button. "Add stage" appears below eight. "Separate X and Y" swaps each field for two; turning it off copies X to Y.
- **Polling rate:** one row of radio segments. At seven rates, change it to a drop-down.
- **Scroll acceleration:** a toggle.
- **Switch help:** a collapsed "Switch under the mouse" section: "Choose what the mouse's button adjusts: CPI (pointer speed), PR (polling rate), DT (debounce) or OFF. Debounce can only be changed on the mouse."
- **App tab:** theme (system/light/dark), start with Windows, restore original settings, firmware version, licences and the unofficial notice.
- **Bottom line:** save status and **Undo**.

Keep a small local copy of the last settings read. Over wireless, show it as plain, dated text, not greyed-out controls.

### Connected by cable
```
+------------------------------------------------------+
| [Mouse]  App                      (o) Cable connected |
|------------------------------------------------------|
| DPI stages                      [ ] Separate X and Y  |
| +-----------+ +-----------+ +-----------+ +---------+ |
| |( ) 1    x | |(*) 2 In use| |( ) 3    x | |( ) 4  x | |
| | [   400 ] | | [   800 ] | | [  1200 ] | | [ 1600 ]| |
| +-----------+ +-----------+ +-----------+ +---------+ |
|   (stages 5-8 in a second row)          [+ Add stage] |
| Polling rate       [125] [250] [500] [* 1000 Hz]      |
| Scroll acceleration                       Off  (o  )  |
| > Switch under the mouse                              |
|------------------------------------------------------|
| Saved on the mouse                            [Undo]  |
+------------------------------------------------------+
```

### Receiver only
```
+------------------------------------------------------+
| [Mouse]  App                  (~) Wireless receiver   |
| i  Plug in the USB cable to change settings.          |
|    Your saved settings still work wirelessly.         |
|                                                      |
| Last read over cable, 20 Dec 2026, 14:05              |
| DPI 400, 800, 1200 ...   1000 Hz   Scroll accel. off  |
| DPI in use may have changed on the mouse since.       |
+------------------------------------------------------+
```

### Nothing found
```
+------------------------------------------------------+
| [Mouse]  App                       (x) Not connected  |
|              No M68 Pro found                         |
|    Connect the mouse with a USB data cable.           |
|    This page updates by itself.                       |
|                   [Check again]                       |
+------------------------------------------------------+
```

### Applying / error
```
| [   850 ]  Saving...        | Saving to the mouse...   |

| !  The change was not saved.                           |
|    The mouse still uses 800 DPI.   [Try again] [Dismiss]|
```

## Visual spec

Contrast was calculated with the WCAG formula, rounded down.

| Token | Light | Dark | Lowest contrast on window/card/selected (light, dark) |
|---|---|---|---|
| Window | `#F5F6F8` | `#17191D` | - |
| Card | `#FFFFFF` | `#212429` | - |
| Selected tile | `#E3F3F2` | `#17393A` | - |
| Text | `#1B1D21` | `#F1F3F5` | 14.7, 11.2 |
| Secondary text | `#5A606B` | `#AEB4BE` | 5.5, 5.9 |
| Control border | `#7B818C` | `#7C838F` | 3.4, 3.2 |
| Accent, focus | `#0B6E6E` | `#5CC8C4` | 5.2, 6.2 |
| Text on accent | `#FFFFFF` | `#082625` | 6.0, 7.9 (on accent) |
| Success text / fill | `#1E6B3A` / `#E6F4EA` | `#7BD197` / `#1B3324` | 5.7, 7.3 (on fill) |
| Warning text / fill | `#7A4B00` / `#FFF3DC` | `#F2BE62` / `#3A2D14` | 6.7, 7.8 (on fill) |
| Error text / fill | `#B3261E` / `#FDECEA` | `#FF9C94` / `#43211F` | 5.7, 7.0 (on fill) |

- **Type:** system font. Body 14/20, caption 12/16, DPI value and page title 20/28 semibold, per the [Windows type ramp](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography). Sentence case.
- **Spacing:** [8 between buttons, 12 between content areas, 16 to surface edges](https://learn.microsoft.com/en-us/windows/apps/design/basics/content-basics). Controls 32 high; remove button 24.
- **Corners:** [4 px for controls, 8 px for overlays](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry). Cards also 8 **[J]**.
- **Depth:** flat fills and 1 px borders. No blur, gradients or looping animation.
- **States:** selection also has a filled radio and "In use"; statuses have an icon and words. Focus is a 2 px accent ring with a 2 px gap.

## Interaction rules [J]

- **Apply:** no Apply button. Radios and toggles save on click; numbers save on Enter or leaving the field, never per keystroke. Escape cancels an edit.
- **Saving:** send one write at a time and keep only the newest waiting change. Keep the page usable. Show "Saved" only after read-back.
- **Failure:** show the value read from the mouse. If it cannot be read, say so. Never retry endlessly.
- **Undo:** one level, for the last change, including removed stages. It is itself verified. Clear it when the mouse disconnects.
- **Backup:** back up silently before the first write; if that fails, do not write. "Restore original settings" lists the values and asks for confirmation.
- **Validation:** whole numbers from 50 to 26,000. Show errors below the field, keep the typed text and write nothing. Keep at least one stage; allow duplicates; never reorder. Removing the active stage selects its neighbour.
- **External changes:** re-read when the window gains focus and after reconnecting, without overwriting a field being edited.
- **Closing:** finish a pending write first. If an edit is invalid, close without saving it.
- **Keyboard:** Tab follows reading order; arrows move within radio groups; Up/Down changes DPI by 50, Shift by 500, saving only on commit; Ctrl+Z undoes outside text fields. Ignore the mouse wheel in DPI fields.
- **Tray:** left-click opens or focuses the window. Menu: **Open OpenM68**, Start with Windows (check mark), Exit. Put status in the tooltip. No notifications on connect or disconnect.

## Wording

| Situation | Text |
|---|---|
| Reading | Reading settings from the mouse... |
| Saved | Saved on the mouse |
| Undone | Change undone |
| Bad DPI | Enter a whole number from 50 to 26,000. |
| Write rejected | The change was not saved. The mouse still uses 800 DPI. |
| Unplugged while saving | The cable was unplugged before the change could be checked. Reconnect it to see the current setting. |
| Device busy | Could not open the mouse. Close other mouse software, then try again. |
| Backup failed | Nothing was changed because the backup could not be saved. |
| Restore prompt | Replace the current mouse settings with the backup from 20 Dec 2026? [Restore] [Cancel] |
| Tray tooltip | OpenM68 - Cable connected |

## Slint risks and fallbacks

| Risk | Response |
|---|---|
| `Cargo.toml` disables default features and omits [`accessibility`](https://docs.rs/crate/slint/latest/features), so screen readers get nothing | Enable it and measure the size cost |
| Software-renderer fixes are recent: [blank startup window (1.18.1), shadows and the Windows default font (1.19.0)](https://github.com/slint-ui/slint/blob/master/CHANGELOG.md) | Require 1.19.1 or later; the design needs no shadows |
| [No transforms or layer opacity](https://docs.slint.dev/latest/docs/slint/reference/common/) in the software renderer; [backdrop blur only in other renderers](https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle/) | Use solid colours; swap chevron icons instead of rotating them |
| [`Palette` colours are read-only](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/globals/palette/); only `color-scheme` can be set | Put tokens in our own global keyed to it; build custom tiles, segments and toggle |
| Custom widgets are silent by default | Set role, label, checked state and value; use `accessible-live-region` for status |
| Slint's [tray element](https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon/) would load Slint in the resident process | Keep the native tray program |

## Not verified

- Nothing was prototyped: text sharpness at 125/150% scaling, memory use and Narrator behaviour need testing.
- Whether Slint follows Windows' [text size setting](https://learn.microsoft.com/en-us/windows/apps/develop/input/text-scaling) (up to 225%) or contrast themes. Test both; let text wrap and the page scroll.
- The sensor's real DPI step, and whether unequal X and Y work. Read-back proves storage, not sensor behaviour.
- The exact effect of each underside switch position comes from the project brief.
- Opinions about other software are partly anecdotal. No good evidence was found on their save or undo behaviour.
