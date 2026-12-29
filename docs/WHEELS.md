# Wheel Hardware, Input Mapping & Force-Feedback Protocol Reference

This document is an exhaustive, self-contained compilation of the USB vendor/product IDs, browser Gamepad API axis and button layouts, force-feedback protocols, and operating-system/firmware quirks for **177** racing wheels, pedals, shifters, handbrakes, standalone rims, accessories, and Sony DualSense / DualShock controllers.

The machine-readable companion to this document lives at [`data/wheels.json`](../data/wheels.json) and is kept in automated byte-for-byte sync with `ffb_core::devices` (its fields are explained in [DATABASE.md](DATABASE.md)) (`151` core racing hardware rows + `21` additional documented IDs + `5` Sony controllers = **`177` entries**).

### How to read the tables

- **Buttons:** `b4` means Gamepad API `buttons[4]` (**0-based**). DirectInput, HID, and most manuals count from 1, so DirectInput button *n* (HID Button usage *n*) is `b(n − 1)`: DirectInput button 5 is `b4`. Every button index below is converted to 0-based unless a column explicitly notes 1-based numbering.
- **Axes:** `a2` means `axes[2]`. Each axis lists its HID Generic Desktop usage (`X`, `Y`, `Z`, `Rx`, `Ry`, `Rz`, `Slider`, `Dial`) alongside the index Chrome and Edge assign on Windows and macOS.
- **IDs:** USB vendor and product IDs in lowercase hex (`vendor:product`), matching `Gamepad.id`.
- **Rest:** a pedal resting at **`+1`** reads `+1` released and `−1` fully pressed (logical maximum at rest). A pedal resting at **`−1`** reads `−1` released and `+1` fully pressed.
- **Confidence labels:**
  - **confirmed:** backed by a driver's device table, manufacturer documentation, or two independent reports.
  - **single:** one report or driver entry.
  - **derived:** deduced from confirmed facts and browser/kernel source code, not yet observed on hardware.
  - **conflict:** sources disagree.
  - **unclear:** identity or mapping is uncertain.
  - **not found:** researched without locating a reliable record.

---

## Force-Feedback Protocols & OS / Hardware Quirks

Every quirk below is encoded directly in `ffb-core` (`devices::quirks`, `backend::*`, and `dualsense`) and verified by unit and golden tests.

### Operating-system backend quirks

| Platform | Backend | Critical Quirks & Rules |
| :-- | :-- | :-- |
| **Windows** | DirectInput 8 (`GUID_ConstantForce`) | **Hidden `WS_POPUP` HWND required:** `SetCooperativeLevel(DISCL_EXCLUSIVE \| DISCL_BACKGROUND)` fails on message-only (`HWND_MESSAGE`) windows on several wheel drivers. Always create a hidden top-level `WS_POPUP` window owned and message-pumped on the RT thread itself.<br>**WebHID coexistence (`ERROR_BUSY` / `0x800700AA`):** DirectInput exclusive mode collides with an open WebHID handle in Chrome/Edge. Open the wheel lazily on the first force sample or direction test and release it after `3 s` idle.<br>**Sign convention:** DirectInput directions point *from* the force source, so positive magnitude along `+X` pushes the rim left; negate sim force (`+ = right`) into `DICONSTANTFORCE.lMagnitude` (`-10000..=10000`, banker's rounding).<br>**Non-fatal optional properties:** Some drivers return `ERROR_BUSY` (`0x800700AA`) on `SetProperty(DIPROP_AUTOCENTER)` or `DIPROP_FFGAIN` while still executing constant force cleanly — log as a note and continue. |
| **macOS** | IOKit HID (`IOHIDManager`) | **Three native protocols:** Logitech RS50 / G PRO direct-drive (`0xFFFD` KF), classic Logitech (`lg4ff` 7-byte), and standard USB HID PID (usage page `0x0F`).<br>**Input Monitoring permission:** `kIOReturnNotPermitted` (`0xe00002e2`) or `kIOReturnNotPrivileged` (`0xe00002c1`) means macOS denied HID open — enable the host terminal/app in **System Settings → Privacy & Security → Input Monitoring** and restart.<br>**No Thrustmaster driver:** Thrustmaster bases stay on start-up IDs (`b65d`, `b66d`) until a separate tool sends USB control request `83`. |
| **Linux** | `evdev` (`FF_CONSTANT`) | **Read-write device permissions:** `/dev/input/event*` and `/dev/hidraw*` default to `root:input` read-only or inaccessible. Install [`contrib/99-racing-wheels.rules`](../contrib/99-racing-wheels.rules) (`MODE="0660", TAG+="uaccess"` with explicit `VID:PID` pairs).<br>**Direction & scaling:** Upload one infinite `FF_CONSTANT` effect (`replay.length = 0`, `direction = 0x4000` = 90° along `+X`, `level = round(-force * 0x7fff)`), with `FF_GAIN = 0xFFFF` and `FF_AUTOCENTER = 0`. Matches `hid-pidff` and `hid-lg4ff` (`ff-memless` computes `sin(direction) * level`).<br>**Buttonless pedals:** Pedals without buttons (e.g. Conspit CPP.LITE `3514:0005`) are ignored by Linux `joydev`/Chromium unless tagged `ENV{ID_INPUT_JOYSTICK}="1"`. |
| **Browser (WebHID)** | Chrome / Edge on Windows | **Shuffled HID PID array usages:** Chromium reconstructs Windows HID descriptors from preparsed data and sorts items by bit offset with an unstable sort (`services/device/hid/hid_service_win.cc: CreateReportDescriptions`). Array usages sharing one bit offset arrive scrambled (on MOZA R9, Constant Force arrived as Friction and Damper as Square, silently producing zero torque). Restore `Effect Type`, `Effect Operation`, `Block Load`, and `Device Control` selectors to canonical USB HID PID specification order.<br>**`0..0` 1-bit flags:** Some bases (e.g. MOZA R9) declare 1-bit `X`, `Y`, `Direction Enable`, and `Device Control` flags with logical range `0..0`. Treat `0..0` as full bit-width (`0..1`) so `1` can still be encoded.<br>**Bit-flag Device Control:** Accept both selector arrays and individual 1-bit flags for `Reset`, `Stop All`, and `Enable Actuators`.<br>**No USB control transfers:** WebHID cannot issue USB vendor control request `83` (Thrustmaster mode switches). |

### Brand-specific hardware quirks

- **MOZA (`346e`):**
  - **Explicit `+X` DirectInput direction (`--direction 1`):** MOZA's Windows DirectInput driver outputs **zero torque** when `DIEFFECT.rglDirection` is `0` (Microsoft `FFConst`'s legacy value). Always pass `rglDirection = [1]` (`+X`, default in `librecorsa-ffb-bridge`).
  - **HID PID:** `0..0` 1-bit flags and bit-flag `Device Control`; LibreCorsa drives an R9 V2 with a KS rim over browser WebHID. This bridge has not been tried on one.
- **Simagic (`0483:0522`, `3670:0500`–`0502`, `1234:bead`):**
  - **Alpha EVO non-fatal `AUTOCENTER` refusal:** Returns `ERROR_BUSY` (`0x800700AA`) from `SetProperty(DIPROP_AUTOCENTER)` while accepting constant force normally. Never abort open on `AUTOCENTER` / `FFGAIN` failure.
  - **Polarity report:** An Alpha EVO unit pulled in the opposite direction during a player test — do not hard-flip globally; offer an invert toggle + `Test direction`.
  - **Compatibility mode (`1234:bead`):** Reuses vJoy's default VID:PID; tools that filter out virtual joysticks may accidentally skip it.
- **Logitech RS50 & G PRO (`046d:c276`, `c272`, `c268`):**
  - **macOS vendor HID interface `0xFFFD` ("KF" protocol):** Drives the base via 64-byte output report `0x01` on usage page `0xFFFD` (following `mescon/logitech-rs50-linux-driver` section 4):
    - Byte `0` = `0x01` (report ID), byte `4` = command (`0x01` stream, `0x03` start/arm, `0x04` stop), byte `5` = rolling sequence counter (`1..=255`, wrapping).
    - Stream torque is 16-bit little-endian offset binary (`0x0000` full left, `0x8000` neutral, `0xFFFF` full right; `+` turns right without sign negation), written into bytes `6..=7` and duplicated in bytes `8..=9`.
    - **No TrueForce 68-packet init:** TrueForce's 68-packet initialisation sequence is **deliberately omitted** so an abnormal process exit or crash can never lock the wheel base into an unrecoverable state.
    - **Clean teardown:** Send **20 neutral (`0x8000`) stream packets** `1 ms` apart, then `CMD_STOP` (`0x04`), then `CMD_START` (`0x03`) so the base returns cleanly to idle and stays ready for the next session.
- **Logitech Classic (`lg4ff`) & HID++:**
  - **Classic 7-byte (`c299`, `c29b`, `c29a`, `c24f`, `c266`):** 40°–900° rotation range; 7-byte HID commands (the same ones Linux `hid-lg4ff` sends). Five rim rev LEDs supported on G27 (`c29b`), G29 (`c24f`), and G923 PlayStation PC mode (`c266`).
  - **HID++ 2.0 (`c262` G920, `c26e` G923 Xbox):** Feature `0x8123`, 180°–900° range, requires PC mode switch first (start-up IDs `c261` / `c26d` are Xbox GIP, not HID).
- **Fanatec (`0eb7`):**
  - **Ambiguous `0eb7:0004`:** Shared by both a physical belt-drive ClubSport Wheel Base V2.5 and any direct-drive base in yellow PC compatibility mode; product strings do not distinguish them.
  - **WebHID vendor query (`0xFF`):** Base and rim identity can be queried via 64-byte report ID `0xFF` (see [Fanatec Rims](#rims) below).
- **Asetek (`2433`):**
  - **High-torque mode:** Bases power up in low-torque safety mode; high-torque mode must be enabled after power-up for full force. Units may boot-loop under older Linux kernels (`linux-steering-wheels`).
- **VRS (`0483:a355`, `cb52`, `a44c`):**
  - **Power-saving mode:** Some DirectForce Pro units enter a power-saving state that temporarily drops force feedback while steering and buttons continue reporting.
  - **`0483:a44c` (R295):** Requires continuous polling on Linux to avoid rebooting every 8–10 seconds.
- **Thrustmaster (`044f`):**
  - **Start-up mode switches (USB control request `83`):** Bases enumerate on a start-up ID (`b65d`, `b664`, `b67e`, `b688`, `b691`, `b69c`, `b6a5`) until Thrustmaster's Windows driver, `tmdrv`, or `hid-tminit` switches them (see [Start-up IDs and mode switching](#start-up-ids-and-mode-switching)).
  - **HID PID selector order (Windows driver):** see [PID selector order](#pid-selector-order-under-thrustmasters-windows-driver).
  - **Protocol split:** T300RS / T-GT II / T248 / T128 / TX / TS-XW / TS-PC use `hid-tmff2` (63-byte command reports; 31-byte for T300RS PS4 mode `b66d`); T150 (`b677`) and TMX (`b67f`) use HID PID where exposed; T500RS (`b65e`) is DirectInput-only.
- **PXN / Lite Star OEM (`11ff`, `36e6`):**
  - `11ff` is Lite Star's OEM VID shared across PXN, Ardor, Imola, and GT987. On Linux, `hid-universal-pidff` converts periodic effects to sine waves. A player has confirmed a PXN V99 (`11ff:3245`) over browser WebHID in Chrome on Windows, with custom `Set Effect` values. This bridge has not been tried on one, and does not send those values.
- **Sony DualSense / DualSense Edge / DualShock 4 (`054c`):**
  - See [Sony DualSense & DualShock 4](#sony-dualsense--dualshock-4) below for complete USB `0x02`, Bluetooth `0x31` (IEEE CRC-32 with `0xA2` seed), Bluetooth `0x32` (3 kHz stereo s8 haptics), 48 kHz 4-channel USB voice-coil audio haptics, and adaptive-trigger protocol encodings.

---

## How Browsers Number Wheel Inputs

A racing wheel is not a standard gamepad, so browsers pass its HID inputs through in raw order, which varies by browser and operating system. None of the direct-drive brands below appear in Chromium's known-gamepad list, so they report an empty `mapping` and keep raw ordering.

### Chrome and Edge on Windows and macOS

Chrome reads Raw Input on Windows and IOKit HID on macOS, numbering both identically (Chromium `device/gamepad/raw_input_gamepad_device_win.cc` and `gamepad_device_mac.mm`; **confirmed**). Edge and other Chromium browsers share this code.

| HID usage | X | Y | Z | Rx | Ry | Rz | Slider | Dial | Wheel | Hat switch |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| Axis | `a0` | `a1` | `a2` | `a3` | `a4` | `a5` | `a6` | `a7` | `a8` | `a9` |

- **Axes:** index equals Generic Desktop usage `− 0x30`, up to 16 axes. Usages outside `0x30`–`0x39` (such as Simulation page Accelerator or Brake) take the first free index. Handling of duplicate usages (e.g. two Sliders) is **unclear**: two readings of Chromium's source disagree on whether the second axis is dropped or placed in the next free slot. On macOS, input elements with usages below `0x30` (such as vendor-page fields) are skipped.
- **Hat:** the D-pad hat is a single axis (`a9`) resting above `1` (about `+1.29`). For a hat declared `0`–`7`, the eight directions step clockwise from up in increments of `2/7`: up `−1`, right `−0.43`, down `+0.14`, left `+0.71`, up-left `+1` (**derived**).
- **Buttons:** index equals HID Button usage `− 1`, capped at **32 buttons**. Buttons 33 and above never reach the page, hiding most of Simucube's and Asetek's 128 buttons, Fanatec's encoders, and rotary knobs on some rims.
- **Id:** `Gamepad.id` formats as `Name (Vendor: 046d Product: c24f)`.

All axis indices in this document follow this convention. Firefox on Windows produces the same indices.

### Chrome on Linux

Chrome on Linux reads the kernel's `joydev` interface rather than the HID descriptor (`gamepad_device_linux.cc`; **confirmed**), so indices depend on which kernel driver owns the device:

- **Axes** are packed in order of their `ABS` codes on the device. The kernel maps `Slider` to `ABS_THROTTLE` (`6`) and `Dial` to `ABS_RUDDER` (`7`).
- **Hat** is exposed as two axes (`ABS_HAT0X` and `ABS_HAT0Y`), each reporting `−1`, `0`, or `+1` and resting at `0`. Because they sort after other `ABS` codes, they are usually the last two axes — naive "wait for any moving axis" calibration can mistake them for pedals.
- **Buttons** are packed in key-code order.

Examples (**derived**):

| Setup | `a0` | `a1` | `a2` | `a3` | Hat |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Logitech G29 with `hid-lg4ff` | steering | clutch | throttle | brake | `a4`, `a5` |
| Thrustmaster base on `hid-generic` | steering | brake | throttle | clutch | `a4`, `a5` |
| Thrustmaster base with `hid-tmff2` | steering | clutch | throttle | brake | `a4`, `a5` |

`hid-tmff2` replaces the report descriptor of the T300 (normal mode), TX, TS-PC, and TS-XW, which explains why the last two rows differ.

### Firefox

| OS | Axes | Hat | Buttons | Firefox source |
| :-- | :-- | :-- | :-- | :-- |
| Windows | Usage `− 0x30`, same as Chrome | `a9` | Usage `− 1` | `WindowsGamepad.cpp`, `GamepadRemapping.cpp` |
| macOS | Descriptor element order, not usage; Simulation page Accelerator and Brake count as axes | Appended as an axis; rest value not checked | Element order | `CocoaGamepad.cpp` |
| Linux (`evdev`) | A device with `BTN_GAMEPAD` is remapped as a standard gamepad; any other in `ABS`-code order, packed | Two axes, same as Chrome on Linux | Key-code order | `LinuxGamepad.cpp` |

All entries above are **confirmed** from Firefox's `dom/gamepad/` source. On macOS, Firefox's indices cannot be predicted from HID usages and must be learned by pressing. Firefox formats `Gamepad.id` as `046d-c24f-Name`.

### Safari

Not researched.

---

## Shared Vendor IDs and Split Devices

Two quirks apply across brands.

**Shared vendor IDs.** Several makers share a silicon vendor's or open registry's vendor ID, so **always match the full `vendor:product` pair**, never the vendor ID alone (enforced by `ffb_core::devices::SHARED_VENDOR_IDS` and [`contrib/99-racing-wheels.rules`](../contrib/99-racing-wheels.rules)):

| Vendor ID | Registry / Silicon Owner | Wheel devices on it |
| :-- | :-- | :-- |
| `0483` | STMicroelectronics | Simagic bases, rims, and P1000 pedals; VRS DirectForce Pro & R295 |
| `16d0` | MCS (resells PIDs) | Simucube 1 / 2 / Link Hub; also unrelated gamepad adapters at `0d04`–`0d07` and `0a60` |
| `045b` | Hitachi / Renesas | FFBeast Wheel (and flight joystick/rudder) |
| `1209` | pid.codes | OpenFFBoard and Conspit Ares stock firmware |
| `1fc9` | NXP | SimXperience AccuForce Pro |
| `11ff` | Lite Star (OEM) | PXN V10/V99/V12/V900, Ardor Silverstone V2, Imola, Lite Star GT987 |
| `10c4` | Silicon Labs | Heusinkveld legacy pedals |
| `16c0` | VOTI / V-USB | Leo Bodnar BU0836-LC |
| `cafe` | TinyUSB example ID | Simnet pedals |
| `1234:bead` | vJoy default ID | Any Simagic base in compatibility mode |

**Split USB devices.** On several brands the rim enumerates as its own USB device, so paddles and buttons arrive on a separate `Gamepad` from steering:

- **Asetek:** rim `2433:f203` (**single**).
- **Cammus (separate mode):** rims `3416:1021` (**confirmed**) and `3416:1023` (**single**).
- **Conspit:** rim `3514:0007` (**single**).
- **Simagic:** GT Neo rim `3670:0805` and FX / FX Pro rim `0483:0529`, in their USB modes.
- **Simucube:** wireless rim buttons arrive on the Link Hub `16d0:0d66` when connected (**confirmed**).

Standalone USB pedals, shifters, and handbrakes are always separate devices; plugged into a base, they appear on the base's axes and buttons. Input code should scan every connected device when looking for paddles or pedals.

### Unlisted ids from a wheel maker

A vendor id that only one sim-racing maker uses (`346e` MOZA, `0eb7` Fanatec, `3670` Simagic, `2433` Asetek, `3416` Cammus, `3514` Conspit) marks an unlisted product id as that maker's wheel gear (`WHEEL_MAKER_VENDORS`, `wheelMakerVendors` in `data/wheels.json`). It does not say which piece of gear it is, and a listed id always wins. Logitech and Thrustmaster are left out because they make other controllers too, and no shared id above counts.

### Which device the bridge drives

With several force-feedback devices plugged in, the bridge takes them in this order (`devices::steering_rank`): a listed wheel base; an unlisted device whose name says it is wheel gear; one known only by a wheel maker's vendor id; any other force-feedback device; and last, pedals, handbrakes, shifters, rims and virtual joysticks such as vJoy. The order only ranks them: a device in the last group is still opened when it is the only one. `--device` picks by name.

---

## MOZA

MOZA Racing's vendor ID is `346e`. Entries below come from MOZA's integration notes (converted from 1-based DirectInput numbering) and are **confirmed**. Rim buttons arrive on the attached base.

### IDs

| Device | Kind | Default | Compatibility mode | Xbox mode |
| :-- | :-- | :-- | :-- | :-- |
| R16 | base | `346e:0000` | `346e:0010` | `346e:0018` |
| R21, R21 Ultra, R25 Ultra | base | `346e:0000` | `346e:0010` | `346e:0019` |
| R12 | base | `346e:0006` | `346e:0016` | `346e:001c` |
| R9 | base | `346e:0002` | `346e:0012` | `346e:001a` |
| R5 | base | `346e:0004` | `346e:0014` | `346e:001b` |
| R3 | base | `346e:0005` | `346e:0015` | `346e:0017` |
| CRP Pedals | pedals | `346e:0001` | `346e:0011` | — |
| SR-P Pedals | pedals | `346e:0003` | `346e:0011` | — |
| mBooster | pedals | `346e:0008` | `346e:0013` | — |
| Handbrake | handbrake | `346e:001f` | — | — |
| H Shifter | shifter | `346e:001e` | — | — |
| S Shifter | shifter | `346e:0023` | — | — |
| Universal Hub | accessory | `346e:0020` | — | — |
| E-Stop | accessory | `346e:0021` | — | — |
| Switches | accessory | `346e:0024` | — | — |
| CM2 Digital Dash | accessory | `346e:0025` | — | — |
| AB9 | flight base | `346e:1000` | — | `346e:1080` |
| AB6 | flight base | `346e:1002` | — | `346e:1082` |

- R16, R21, R21 Ultra, and R25 Ultra share `0000` and `0010` (R21 and both Ultras also share `0019`); CRP and SR-P share `0011` in compatibility mode.
- AB9 and AB6 are force-feedback flight bases, not wheels.

### Buttons

On CS, GS, RS, FSR, ES, and KS rims (default PC-mode IDs):

| Control | DirectInput (1-based) | Gamepad API |
| :-- | :-- | :-- |
| Left paddle (shift down) | 13 | `b12` |
| Right paddle (shift up) | 14 | `b13` |
| Left D-pad up / right / down / left | 5, 6, 7, 8 | `b4`, `b5`, `b6`, `b7` |
| D-pad push (`A` on ES) | 1 | `b0` |

- Left D-pad reports as four buttons, not a hat. Confirmed on R3 and R9 V2 + KS.

### Pedals and axes

Base with pedals plugged into it:

| Input | Usage | Axis |
| :-- | :-- | :-- |
| Steering | `X` | `a0` |
| Clutch paddles, combined | `Y` | `a1` |
| Throttle | `Z` | `a2` |
| Clutch paddles, individual | `Rx`, `Ry` | `a3`, `a4` |
| Brake | `Rz` | `a5` |
| Clutch pedal | `Slider` | `a6` |
| Handbrake | `Dial` | `a7` |

Standalone USB CRP (`0001`) and SR-P (`0003`) pedals map throttle to `Rx` (`a3`), brake to `Ry` (`a4`), and clutch to `Rz` (`a5`). All MOZA pedals rest at **`−1`**.

---

## Logitech

Logitech's vendor ID is `046d`.

### IDs

| ID | Device | Kind | Mode | Confidence | Sources |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `046d:c24f` | G29 | base | Native (PS3 switch, post mode-switch) | confirmed | kernel, SDL, usb.ids |
| `046d:c260` | G29 | base | PS4 switch position | confirmed | usb.ids, SDL, presets |
| `046d:c261` | G920 | base | Xbox mode at start-up (not HID) | single | SDL |
| `046d:c262` | G920 | base | PC (HID++) | confirmed | kernel, g920-mac |
| `046d:c266` | G923 for PlayStation & PC | base | PC | confirmed | new-lg4ff, logitech-rs50-linux-driver |
| `046d:c267` | G923 for PlayStation & PC | base | PlayStation mode at start-up | confirmed | new-lg4ff, SDL, logitech-rs50-linux-driver |
| `046d:c26d` | G923 for Xbox & PC | base | Xbox mode at start-up | confirmed | logitech-rs50-linux-driver, SDL, linux-steering-wheels |
| `046d:c26e` | G923 for Xbox & PC | base | PC (HID++) | confirmed | kernel |
| `046d:c268` | G PRO for PlayStation & PC | base | PC | confirmed | SDL, oversteer, logitech-rs50-linux-driver |
| `046d:c269` | G PRO for PlayStation & PC | base | PS4 / PS5 mode | single | SDL |
| `046d:c272` | G PRO (Xbox & PC) / RS50 in G PRO compat mode | base | PC | confirmed (G PRO), single (RS50) | logitech-rs50-linux-driver, rp-wheel-bridge, SDL, oversteer |
| `046d:c275` | RS50 (Xbox edition) | base | Start-up | single | logitech-rs50-linux-driver |
| `046d:c276` | RS50 | base | Native | confirmed | logitech-rs50-linux-driver, driver DB, presets |
| `046d:c274` | RS50 | base | PlayStation mode | single | rs50_th8a |
| `046d:c26a` | G PRO Racing Pedals (USB) | pedals | PC | single | presets |
| `046d:c26b` | RS H-Shifter (USB) | shifter | PC | single | logitech-rs50-linux-driver |
| `046d:c278` | RS Shifter & Handbrake (USB) | shifter / handbrake | PC | single | logitech-rs50-linux-driver |
| `046d:c273` | G Racing Adapter | accessory | PC | single | logitech-rs50-linux-driver |
| `046d:c294` | Driving Force / DF-EX / classic compat mode | base | Compatibility | confirmed | kernel |
| `046d:c298` | Driving Force Pro | base | Native | confirmed | kernel |
| `046d:c299` | G25 | base | Native | confirmed | kernel |
| `046d:c29a` | Driving Force GT | base | Native | confirmed | kernel |
| `046d:c29b` | G27 | base | Native | confirmed | kernel |
| `046d:c29c` | Speed Force Wireless (Wii) | base | — | confirmed | kernel |
| `046d:c295` | MOMO Force | base | Native | confirmed | kernel |
| `046d:ca03` | MOMO Racing | base | Native | confirmed | kernel |
| `046d:ca04` | Formula Vibration Feedback | base | Native | confirmed | kernel |
| `046d:c293` | WingMan Formula Force GP | base | Native | confirmed | kernel |

### Modes

- **Compatibility mode (`c294`):** Driving Force Pro, G25, G27, Driving Force GT, and G29 boot as `c294` until G HUB / LGS / `lg4ff` / `usb_modeswitch` sends the native switch command. `lg4ff` distinguishes models by `bcdDevice` (`value/mask`): DFP `0x1000/0xf000`, G25 `0x1200/0xff00`, G27 `0x1230/0xfff0`, DFGT `0x1300/0xff00`, G29 `0x1350/0xfff8` or `0x8900/0xff00`. Browsers do not expose `bcdDevice`.
- **Start-up IDs:** G920 `c261 → c262`; G923 Xbox `c26d → c26e`; G923 PS `c267 → c266`; RS50 `c275 → c276`. `c261` and `c26d` are Xbox GIP (non-HID) before switching.
- **PlayStation mode (`c269`):** G PRO sends a 64-byte DualShock 4-style report with steering/pedals in bytes 43–50 and pedals resting at `0xFFFF` (**single**, `rp-wheel-bridge`).

### Buttons

**G29 (`c24f`) and G923 PlayStation PC mode (`c266`)** (**confirmed**):

| `b` | Control | `b` | Control |
| :-- | :-- | :-- | :-- |
| `0` | Cross | `12`–`17` | Driving Force Shifter gears 1–6 |
| `1` | Square | `18` | Shifter reverse |
| `2` | Circle | `19`, `20` | Plus, Minus |
| `3` | Triangle | `21`, `22` | Red dial CW / CCW |
| `4` | Right paddle | `23` | Enter (dial push) |
| `5` | Left paddle | `24` | PS |
| `6`, `7` | R2, L2 | `a9` | D-pad (hat) |
| `8`, `9` | Share, Options | `10`, `11` | R3, L3 |

**G920 (`c262`):** `b0`–`b3` A/B/X/Y (**confirmed**), `b4` right paddle, `b5` left paddle (**confirmed**), `b6` Menu / `b7` View (**single**, one game's presets swap them), `b8` RSB, `b9` LSB, `b10` Xbox, `b11` reverse, `b12`–`b17` gears 1–6, `a9` D-pad hat (**confirmed**).

**G923 Xbox (`c26e`):** paddles `b4`/`b5` (**confirmed**); reverse `b11`, gears `b12`–`b17`, plus/minus/dial `b19`–`b23` (**single**).

**RS50 (`c276`) and G PRO (`c268`, `c272`)** (**confirmed**, note `X` precedes `B`; G PRO declares 92 buttons, Chrome exposes 32):

| `b` | Control | `b` | Control |
| :-- | :-- | :-- | :-- |
| `0`, `1`, `2`, `3` | A, X, B, Y | `12`–`18` | RS H-Shifter gears 1–7 |
| `4`, `5` | Right paddle, Left paddle | `20` | Shifter reverse |
| `6`, `7` | RT, LT | `21`–`23` | Right encoder CW / CCW / push |
| `8`, `9` | View / Camera, Menu | `24`–`26` | Left encoder CW / CCW / push |
| `10`, `11` | RSB, LSB | `27`–`29` | G1, GL, GR |
| `a9` | D-pad (hat) | | |

**G27 (`c29b`) and G25 (`c299`):** Paddles `b4` right / `b5` left (**confirmed**); gears are a **conflict** (`b8`–`b13` + reverse `b14` in game presets vs `b12`–`b17` + reverse `b22` in adapter descriptors).

**Driving Force GT (`c29a`):** Paddles `b4` right / `b5` left (**confirmed**); `b0`–`b3` Cross/Square/Circle/Triangle, `b6`–`b11` R2/L2/Select/Start/R3/L3, `b12`/`b13` sequential stick, `b14`–`b20` Return/Plus/Dial/Minus/GT/PS (**single**).

**Compatibility mode (`c294`)** (**single**): paddles swapped (`b4` left, `b5` right), 13 buttons, combined pedals on `Y` (`a1`).

**MOMO Force / MOMO Racing (`c295`, `ca03`):** `b0` shift down, `b1` shift up (**single**).

**Standalone USB accessories** (**single**, `logitech-rs50-linux-driver`): RS H-Shifter (`c26b`) gears 1–7 `b0`–`b6`, reverse `b7`; RS Shifter & Handbrake (`c278`) sequential up `b0`, down `b1`; G Racing Adapter (`c273`) DB9 gears from `b0` (reverse listed at `b6` — verify on hardware).

### Pedals and axes

| Device | Steering | Throttle | Brake | Clutch | Handbrake | Rest | Confidence |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| G29 (`c24f`), G923 PS (`c266`) | `X` `a0` | `Z` `a2` | `Rz` `a5` | `Y` `a1` | — | `+1` | confirmed |
| G920 (`c262`), G923 Xbox (`c26e`) | `X` `a0` | `Y` `a1` | `Z` `a2` | `Rz` `a5` | — | `+1` | confirmed |
| G PRO (`c268`, `c272`), RS50 (`c276`) | `X` `a0` | `Rx` `a3` | `Ry` `a4` | `Rz` `a5` | `Z` `a2` | `−1` | confirmed |
| G25 (`c299`), G27 (`c29b`) | `X` `a0` | `Z` `a2` | `Rz` `a5` | `Y` `a1` | — | `+1` | single |
| Driving Force GT (`c29a`) | `X` `a0` (14-bit) | `Y` `a1` | `Z` `a2` | — | — | `+1` | single |
| Compatibility mode (`c294`) | `X` `a0` | Combined `Y` `a1` | Combined `Y` `a1` | — | — | — | single |
| G Racing Adapter (`c273`) | — | `Y` `a1` | `Z` `a2` | `Rx` `a3` | — | not found | single (12-bit) |
| RS Shifter & Handbrake (`c278`) | — | — | — | — | `Z` `a2` | presumably `−1` | single |

> **DirectInput vs Raw Input mismatch:** Logitech's Windows driver remaps DirectInput axes on G29/G920/G923/G25/G27 (throttle `Y`, brake `Rz`, clutch `Slider`), whereas Chrome reads Raw Input and bypasses the remap. G PRO and RS50 are not remapped.

---

## Thrustmaster

Thrustmaster's vendor ID is `044f`.

### IDs

| ID | Device | Kind | Mode | Confidence | Sources |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `044f:b65d` | "Thrustmaster FFB Wheel" (T150/T300/T500/TMX/TX/T128 start-up; macOS PS3 switch) | base | Start-up | confirmed | kernel, hid-tminit, tmdrv, oversteer |
| `044f:b664` | TX | base | Start-up | confirmed | tmdrv, hid-tminit |
| `044f:b67e` | TMX | base | Xbox (GIP) | confirmed | tmdrv, tmx-t150-panel, hid-tmx |
| `044f:b688` | TS-PC | base | Start-up | single | Thrustmaster-Wheel-MacOs |
| `044f:b691` | TS-XW | base | Start-up | confirmed | tmdrv |
| `044f:b69c` | Likely T128 | base | Start-up | single | hid-tminit |
| `044f:b6a5` | Unknown Thrustmaster base | base | Start-up | single | SimRig |
| `044f:b669` | TX | base | Native | confirmed | tmdrv, hid-tmff2, oversteer |
| `044f:b677` | T150 | base | Native | confirmed | t150_driver, oversteer, crossover-wheel |
| `044f:b67f` | TMX | base | Native | confirmed | tmdrv, oversteer |
| `044f:b66e` | T300RS (PS3 normal) / T-GT II | base | Native | confirmed (T300), single (T-GT II) | hid-tmff2, oversteer |
| `044f:b66f` | T300RS (F1 / advanced) | base | Native | confirmed | hid-tmff2, oversteer |
| `044f:b66d` | T300RS (PS4) / T248 PS mode 1 | base | Console | confirmed (T300RS) | hid-tmff2, crossover-wheel |
| `044f:b69d` | T248 | base | Console (PS mode 2) | single | my-linux-t248r-panel |
| `044f:b65e` | T500RS | base | Native | confirmed | tmdrv, hid-tmff2, oversteer |
| `044f:b662` | T500RS with F1 wheel | base | Native | single | presets |
| `044f:b684` | T-GT / T-GT II | base | PC | confirmed | actools, presets |
| `044f:b681` | T-GT (unsupported mode) | base | Compatible | single | presets |
| `044f:b689` | TS-PC Racer | base | Native | confirmed | hid-tmff2, oversteer |
| `044f:b692` | TS-XW | base | Native | confirmed | tmdrv, hid-tmff2, oversteer |
| `044f:b696` | "Thrustmaster Advanced Mode Racer" (T248 PC, T128, SF1000/Hypercar rims, reportedly T818) | base | Advanced | confirmed (T818 single) | Thrustmaster KB 1780, hid-tmff2 |
| `044f:b6a1` | T598 | base | Native | single | presets |
| `044f:b668`, `044f:b66a` | T80, T80H | base | Native | single | oversteer |
| `044f:b667`, `044f:b697` | T80 variants | base | Native | single | presets |
| `044f:b660` | TH8A / TH8RS / TH8S shifter | shifter | PC | confirmed (TH8S single) | rs50_th8a, my-linux-t248r-panel |
| `044f:b698` | TH8A Shifter? | shifter | PC | unclear | driver DB |
| `044f:b695` | TSS Handbrake | handbrake | PC | confirmed | presets |
| `044f:b678` | Thrustmaster USB pedals (unclear identity) | pedals | PC | unclear | usb.ids, presets |
| `044f:b371` | T-LCM Pedals | pedals | PC | confirmed | driver DBs, gists |
| `044f:b370` | T-LCM Pro Pedals | pedals | PC | single | driver DBs |

### Start-up IDs and mode switching

Thrustmaster bases switch to their native ID only after receiving **USB control request `83`** (impossible via WebHID; handled by Thrustmaster's Windows driver, `tmdrv`, or Linux `hid-tminit`).

| Base | Request 83 values (`tmdrv`, **confirmed**) | ID progression |
| :-- | :-- | :-- |
| TX | `0x0001`, then `0x0004` | `b664 → b65d → b669` |
| TMX | `0x0001`, then `0x0007` | `b67e → b65d → b67f` |
| TS-XW | `0x000a` | `b691 → b692` |
| T500RS | `0x0002` | `b65d → b65e` |

`hid-tminit` model-code switch table (**confirmed**): `0x0002` T500RS → `0x0002`; `0x0200`/`0x0203`/`0x0204`/`0x0206`/`0x0209` T300RS → `0x0005`; `0x0306` T150RS → `0x0006`.

On **macOS** without a switch tool, T150/T300 stay on `b65d` (PS3 switch), where pedals sit in 8-bit vendor-page fields (`0xFF00`, usages `0x20`–`0x2b`) that Chrome skips, leaving only 12-bit steering `X` and buttons visible (**derived**).

### PID selector order under Thrustmaster's Windows driver

A HID PID descriptor lists some choices as arrays, and the value to send is the choice's position in that list. Thrustmaster's Windows driver (2.11.57) does not list them in the PID spec's order:

| Selector | Order the driver declares (usage ids on page `0x0F`) |
| :-- | :-- |
| Effect Type | Constant `26`, Square `30`, Triangle `32`, Sine `31`, Sawtooth Up `33`, Sawtooth Down `34`, Spring `40`, Damper `41` |
| Effect Operation | **Stop** `7b`, Start `79`, Start Solo `7a` |
| Block Load Status | Success `8c`, Full `8d`, Error `8e` |
| Device Control | **Reset** `9a`, Stop All `99`, Enable Actuators `97`, Disable Actuators `98`, Pause `9b`, Continue `9c` |

With the spec's order, Start reaches the wheel as Stop: set-up succeeds, every write is accepted and the rim never moves.

The order was measured on a TS-PC Racer (`044f:b689`, and `b696` in Advanced Mode) with Windows' own HID parser. A T150 owner reports that wheel works with it in the browser. It has not been measured on other models. In `data/wheels.json` it is `quirks.pidSelectorOrder`.

Who has to care: code that sends PID reports itself and only sees the descriptor through an API that loses the order, such as WebHID in Chrome on Windows. This bridge is not affected. On Windows it goes through DirectInput, on Linux through evdev, and its own PID encoder (used on macOS) reads the raw descriptor, so it sends whatever order the device declares.

### Buttons & pedals

- **All native bases (`b669`, `b677`, `b67f`, `b66e`, `b66f`, `b65e`, `b684`, `b689`, `b692`, `b696`):** left paddle `b0`, right paddle `b1`, D-pad hat `a9` (**confirmed**). Exceptions: start-up `b65d` and T598 (`b6a1`) place paddles on `b4`/`b5` (**single**).
- **T150 / T300 / T500 PS rim (native, single):** `b0`/`b1` paddles, `b2`–`b5` Triangle/Square/Circle/Cross, `b6`/`b7` Select/Start, `b8`/`b9` R2/L2, `b10`/`b11` L3/R3, `b12` PS.
- **T248 (single):** `b0`/`b1` paddles, `b2`–`b5` face, `b6`/`b7` Create/Options, `b8`/`b9` R2/L2, `b12` PS, `b21`/`b22` L3/R3, `b10`/`b11`/`b13`–`b20`/`b23`/`b24` encoders.
- **TH8A (`b660`):** H-pattern gears 1–7 `b0`–`b6`, reverse `b7` (**single**); sequential `b8`/`b9` direction is a **conflict**. **TSS Handbrake (`b695`):** sequential `b0` down, `b1` up (**single**).
- **Native base pedals (`b669`, `b677`, `b67f`, `b66e`, `b66f`, `b65e`, `b684`, `b689`, `b696`):** steering `X` (`a0`), throttle `Rz` (`a5`), brake `Y` (`a1`), clutch `Slider` (`a6`), rest **`+1`** (**confirmed**). TS-XW (`b692`) brake/clutch is a **conflict** (`Y` vs `Slider`). T598 (`b6a1`): throttle `Slider` (`a6`), brake `Y` (`a1`), clutch `Rz` (`a5`) (**single**).

---

## Fanatec

Fanatec's vendor ID is `0eb7` (Endor AG).

### IDs

| ID | Device | Kind | Mode | Confidence | Sources |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `0eb7:0020` | CSL DD, GT DD Pro, ClubSport DD (DD+ single, GT DD Extreme derived) | base (DD) | PC (red LED) | confirmed | hid-fanatecff, SDL, FanaBridge |
| `0eb7:0004` | ClubSport Wheel Base V2.5 **OR** any DD base in PC compatibility mode | base | Native / Compat (yellow LED) | confirmed | hid-fanatecff, Fanatec manuals |
| `0eb7:0e07` | GT DD Pro | base (DD) | PlayStation (blue LED) | single | hid-fanatecff issue log |
| `0eb7:0e04` | GT DD Pro (PS4 compatibility) | base (DD) | PS4 compat (purple LED) | single | hid-fanatecff issue log |
| `0eb7:0005` | CSL Elite Wheel Base+ (PS4) | base (belt) | Native | confirmed | hid-fanatecff, SDL, oversteer |
| `0eb7:0e03` | CSL Elite Wheel Base | base (belt) | Native | confirmed | hid-fanatecff, SDL, oversteer |
| `0eb7:0001` | ClubSport Wheel Base V2 | base (belt) | Native | confirmed | hid-fanatecff, SDL, oversteer |
| `0eb7:038e` | ClubSport Wheel Base V1 | base (belt) | Native | single | SDL |
| `0eb7:0006` | Podium Wheel Base DD1 | base (DD) | Native | confirmed | hid-fanatecff, SDL, oversteer |
| `0eb7:0007` | Podium Wheel Base DD2 | base (DD) | Native | confirmed | hid-fanatecff, SDL, oversteer |
| `0eb7:0011` | CSR Elite | base (belt) | Native | confirmed | hid-fanatecff, SDL |
| `0eb7:0197` | Porsche 911 Turbo S / GT3 RS V2 / GT2 | base (belt) | Native | confirmed | hid-fanatecff, SDL |
| `0eb7:183b` | ClubSport Pedals V3 (USB) | pedals | PC | confirmed | hid-fanatecff |
| `0eb7:6204` | CSL Elite Pedals (USB) | pedals | PC | confirmed | hid-fanatecff |
| `0eb7:6205` | CSL Pedals Load Cell (USB) | pedals | PC | confirmed | hid-fanatecff |
| `0eb7:6206` | CSL Pedals LC V2 (USB) | pedals | PC | confirmed | hid-fanatecff |

### Rims

Rims have no USB ID; all rim buttons arrive on the base's HID device. Over WebHID, vendor 64-byte report ID `0xFF` can query base and rim identity (`ff 08 01 ff` push-on-change or `ff 08 02` read-now; response `ff 08`: byte `0x02` = base type when `0x03 == 0`, byte `0x18` = rim/hub code, byte `0x1f` = button module: `1` Endurance, `2` Rally; **single**, `FanaBridge`):

- **Base types:** `1`/`2` CS V2/V2.5, `3`/`4` CSL Elite rev 1.0/1.1, `5` CSL Elite+ PS4, `6`/`7`/`8` Podium DD1 / DD1 PS4 / DD2, `9` GT DD Pro, `10` CSL DD, `11`/`12` CS DD/DD+, `13`/`14` Podium DD/DD+, `99` CS V1.
- **Rim/hub codes:** `0x01` CS BMW M3 GT2, `0x02` CS Formula Carbon, `0x03` CS Porsche 918 RSR, `0x04` CS Universal Hub, `0x06` CS Universal Hub Xbox, `0x07`/`0x08` CSL Elite P1 Xbox/PS4, `0x09`/`0x0b` McLaren GT3 V1/V2, `0x0a` CS Formula V2/V2.5, `0x0c` Podium Hub, `0x0e` Podium Bentley GT3, `0x0f`/`0x17` Podium BMW M4 GT3, `0x10` GT DD Pro wheel, `0x11` CSL Universal Hub, `0x12` (`0x0d` in `hid-fanatecff`) CSL Elite WRC, `0x13` CS BMW M3 GT2 V2, `0x14` CS RS, `0x15` CS Universal Hub V2, `0x16` CS F1 Esports V2, `0x18` GT Steering Wheel Extreme, `0x1b` CSL Elite Porsche Vision GT, `0x1c` CS Formula V3, `0x1d` CSL GT3, `0x1e` Wheel Hub.

### Buttons & pedals

**PC-mode buttons** (**confirmed**): `b0`–`b3` Square/Cross/Circle/Triangle (X/A/B/Y), **`b4` right paddle (shift up)**, **`b5` left paddle (shift down)**, `b6`/`b7` R2/L2 (omitted on McLaren GT3 V2), `b8`/`b9` Share/Options, `b10`/`b11` R3/L3, `b12`–`b19` H-shifter reverse + gears 1–7, `b21` PS/Xbox, `b22`–`b24` FunkySwitch CCW/CW/push, `b25` stick push, `b28`/`b29` sequential down/up, `b30`–`b31` toggles, `a9` D-pad hat. Encoders (`37`–`60`) and Formula V3 second FunkySwitch (`97`–`100`) exceed Chrome's 32-button cap.

**Axes:** Steering `X` (`a0`); base-connected pedals occupy `Y` (`a1`), `Z` (`a2`), `Rz` (`a5`) resting at **`+1`**, but per-pedal assignment is a **conflict** (calibrate pedals). Rim analog stick `Rx`/`Ry` (`a3`/`a4`). Standalone USB pedals map throttle `X`, brake `Y` (decreasing when pressed, **single**).

---

## Simagic

| ID | Device | Kind | Mode | Confidence | Sources |
| :-- | :-- | :-- | :-- | :-- | :-- |
| `0483:0522` | Alpha, Alpha Mini, Alpha U, M10 | base | Normal | confirmed | SDL, simagic-ff |
| `3670:0500` | Alpha EVO Sport | base | Normal | confirmed ID; name single | simagic-ff, linux-steering-wheels |
| `3670:0501` | Alpha EVO | base | Normal | confirmed ID; name single | simagic-ff, linux-steering-wheels |
| `3670:0502` | Alpha EVO Pro | base | Normal | confirmed ID; name single | simagic-ff, linux-steering-wheels |
| `1234:bead` | Any Simagic base | base | Compatibility (vJoy ID) | single | simagic-ff |
| `3670:0805` | GT Neo rim (USB mode) | rim | Power up holding rim btn 3 | confirmed ID; mode single | fx-unleashed, monocoque |
| `0483:0529` | FX / FX Pro rim (USB cable) | rim | USB mode | single | fx-unleashed |
| `0483:0525` | P1000 pedals (USB) | pedals | USB mode | confirmed | pedal-curve-lab, iHaptics, monocoque |
| `3670:0902` | P2000 pedals | pedals | USB | single | iHaptics |
| `3670:0903` | P500 pedals | pedals | USB | single | iHaptics |
| `3670:0905` | P700 pedals | pedals | USB | single | iHaptics |

- **FX Pro on USB (`0483:0529`, single):** `b12` right paddle, `b13` left paddle, `b28`/`b27`/`b24`/`b29`/`b25` FunkySwitch up/down/left/right/push, `b14`/`b15` FunkySwitch turn, `b8`–`b11`/`b16`–`b17`/`b21`–`b22`/`b30`–`b31` rotaries, rollers 33–40 past Chrome's 32-button cap.
- **P1000 USB (`0483:0525`, single):** three 16-bit axes on `Rz`/`Ry`/`Rx` (`a5`/`a4`/`a3`), scaled `0`–`4095`.

---

## Simucube

| ID | Device | Kind | Confidence | Sources |
| :-- | :-- | :-- | :-- | :-- |
| `16d0:0d5a` | Simucube 1 | base | confirmed | Simucube docs, SDL |
| `16d0:0d61` | Simucube 2 Sport | base | confirmed | Simucube docs, SDL |
| `16d0:0d60` | Simucube 2 Pro | base | confirmed | Simucube docs, SDL |
| `16d0:0d5f` | Simucube 2 Ultimate | base | confirmed | Simucube docs, SDL |
| `16d0:0d66` | Simucube Link Hub ("SC-Link") | accessory / hub | confirmed | Simucube docs |

- `16d0` is shared with unrelated MCS gamepad adapters (`0d04`–`0d07`, `0a60`, listed as non-wheel accessories in `data/wheels.json`).
- **Axes (confirmed):** `X` (`a0`) unsigned 16-bit steering; `Y` (`a1`) **idles at centre** (never infer pedals from rest value); 6 additional player-assigned 16-bit axes.
- **Buttons (confirmed):** No fixed layout — Simucube Tuner maps 128 slots; Chrome sees slots 1–32. Wireless rims report on the Link Hub (`16d0:0d66`) when connected.

---

## Asetek, Cammus, Conspit, VRS

### Asetek (`2433`)

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `2433:f300` | Invicta | base | confirmed |
| `2433:f301` | Forte | base | confirmed |
| `2433:f303` | La Prima | base | confirmed |
| `2433:f306` | Tony Kanaan Edition | base | confirmed |
| `2433:f203` | La Prima steering wheel | rim (separate USB) | single |

- La Prima base descriptor (`asetek_wheelbase_cli`, **single**): report 4 with `X`/`Y`/`Z`/`Rx`/`Ry`/`Rz`/`Slider`/`Dial` (`0`–`65535`), 128 buttons, **no hat**. Enable high-torque mode after power-up.

### Cammus (`3416`)

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `3416:0301` | C5 | base | confirmed |
| `3416:0302` | C12 | base | confirmed |
| `3416:1021` | C5 steering wheel | rim (separate USB) | confirmed |
| `3416:1023` | C12 steering wheel | rim (separate USB) | single |
| `3416:1018` | CP5 pedals | pedals | single |

- **Separate mode (`fh6-cammus-c5`, single):** Base `0301` = steering `a0` + FFB (no buttons). Rim `1021` = paddles `b8` left / `b9` right, two button D-pads (`b10`–`b13`, `b18`–`b21`), rotaries `b24`/`b25` (`b38`/`b39` and `b48`/`b49` past Chrome's 32-button limit). CP5 pedals `1018` = throttle `a0`, brake `a1`, clutch `a2` (must be connected before base powers on).

### Conspit (`3514`)

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `3514:0301` | Ares (OpenFFBoard 1.15-based) | base | single |
| `3514:0300` | Base dash microcontroller | accessory (no inputs) | single |
| `3514:0005` | CPP.LITE pedals | pedals | single |
| `3514:0007` | H.AO steering wheel | rim (separate USB) | single |
| `1209:ffb0` | Ares on stock firmware | base | confirmed |

- **CPP.LITE (`3514:0005`):** Declares `Rx`, `Y`, `Z` (`0`–`4095`, likely throttle `a3`, brake `a1`, clutch `a2`, **derived**). Exposes zero buttons so requires `ENV{ID_INPUT_JOYSTICK}="1"` on Linux (included in [`contrib/99-racing-wheels.rules`](../contrib/99-racing-wheels.rules)).

### VRS (`0483`, shared STMicroelectronics VID)

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `0483:a355` | DirectForce Pro (uDFP20, DFP15, DFP20) | base | confirmed |
| `0483:cb52` | DirectForce Pro (alternate SDK ID) | base | single |
| `0483:a44c` | VRS R295 steering wheel joystick | flight / unclear | confirmed ID |

- Power-saving mode can drop FFB temporarily while steering/buttons keep working. Linux continuously polls `a44c` to prevent 8–10 s reboots.

---

## PXN, Turtle Beach, Hori & Other Racing Hardware

### PXN & Lite Star OEM (`11ff`, `36e6`, `0079`)

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `11ff:3245` | PXN V10 & V99 | base | confirmed |
| `11ff:1212` | PXN V12 | base | confirmed |
| `11ff:1112` | PXN V12 Lite | base | confirmed |
| `11ff:1211` | PXN V12 Lite 2 | base | confirmed |
| `11ff:2141` | Lite Star GT987 | base | confirmed |
| `11ff:3501` | Imola FFB Wheel | base | single |
| `11ff:f045` | Ardor Silverstone V2 | base | single |
| `11ff:0511` | PXN V900 (XInput) | base (console) | confirmed |
| `0079:1864` | PXN V900 (other mode) | base (compat) | single |
| `36e6:400f` | PXN VD6 | base | confirmed |
| `36e6:400b` | PXN V10 Pro | base | confirmed |
| `36e6:400d` | PXN VD4 | base | single |

- **Buttons (single):** V10/V99 paddles `b4`/`b5`, gears 1–6 `b16`–`b21`, reverse `b22`, hat `a9`. V12/V12 Lite paddles `b30`/`b31` (last slots of Chrome's 32-button cap).
- **Axes (single):** Steering `X` (`a0`), throttle `Z` (`a2`), brake `Rz` (`a5`), clutch `Slider` (`a6`), rest **`−1`**.

### Turtle Beach (`10f5`) & Hori (`0f0d`)

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `10f5:7077` | Turtle Beach VelocityOne Race | base | confirmed |
| `10f5:7096` | Turtle Beach VelocityOne Multi-Shift | shifter | single |
| `10f5:7084`, `7085` | VelocityOne Flight (not wheels) | flight | single |
| `0f0d:0151`, `0152` | Hori Racing Wheel Overdrive (Xbox GIP / XInput) | base (console) | confirmed |

- **VelocityOne Race (single):** Paddles `b4` down / `b5` up, hat `a9`; axes steering `X` (`a0`), throttle `Rx` (`a3`), brake `Ry` (`a4`), clutch `Rz` (`a5`), rest **`−1`**.
- **XInput wheels (Hori, PXN V900, derived):** Steering `a0`, throttle `buttons[7].value` (RT), brake `buttons[6].value` (LT), paddles `b4`/`b5`.

### DIY Bases, Standalone Pedals & Interfaces

| ID | Device | Kind | Confidence |
| :-- | :-- | :-- | :-- |
| `045b:59d7` | FFBeast Wheel | base | confirmed |
| `045b:58f9`, `5968` | FFBeast Joystick / Rudder (not wheels) | flight | confirmed |
| `1209:ffb0` | OpenFFBoard | base | confirmed |
| `1fc9:804c` | SimXperience AccuForce Pro | base | single |
| `10c4:8b02` | Heusinkveld legacy Pro / Ultimate Pedals | pedals | single |
| `16c0:05b7` | Leo Bodnar BU0836-LC load-cell interface | handbrake / pedals | single |
| `cafe:a301` | Simnet pedals | pedals | single |

- **OpenFFBoard (`1209:ffb0`, confirmed):** Report 1 has 64 buttons + 8 signed 16-bit axes (`X`, `Y`, `Z`, `Rx`, `Ry`, `Rz`, `Dial`, `Slider`; Chrome orders `Slider` on `a6`, `Dial` on `a7`, exposes 32 buttons, no hat).

---

## Sony DualSense & DualShock 4

Sony Interactive Entertainment's vendor ID is `054c`. Five controllers are tracked in `ffb_core::devices::GAMEPADS`:

| ID | Controller | Confidence |
| :-- | :-- | :-- |
| `054c:0ce6` | DualSense Wireless Controller | confirmed |
| `054c:0df2` | DualSense Edge Wireless Controller | confirmed |
| `054c:05c4` | DualShock 4 Wireless Controller (gen 1) | confirmed |
| `054c:09cc` | DualShock 4 Wireless Controller (gen 2) | confirmed |
| `054c:0ba0` | DualShock 4 USB Wireless Adaptor | confirmed |

### DualSense Output & Haptics Protocols (`ffb_core::dualsense`, `haptics`, `audio`)

Following Linux `hid-playstation` and John "Nielk1" Klein's MIT-licensed DualSense trigger effect generator (revision 6):

- **Common 47-byte payload (`DS_COMMON_BYTES`):** Encodes compatible rumble (`C_MOTOR_RIGHT` = byte 2, `C_MOTOR_LEFT` = byte 3), mic mute LED (`8`), power save (`9`), right adaptive trigger (`10..21`), left adaptive trigger (`21..32`), motor power attenuation (`36`), `flag2` (`38`, setting `FLAG2_COMPATIBLE_VIBRATION2` on firmware feature version `>= 0x0215` read via feature report `0x20`), lightbar setup (`41`), LED brightness (`42`), 5 player/rev LEDs (`43`), and RGB lightbar (`44..47`).
- **USB output report `0x02` (`47` data bytes):** Report ID `0x02` followed directly by the 47-byte common block.
- **Bluetooth output report `0x31` (`77` data bytes):** Byte `0` = `(seq << 4)` (`0..15`), byte `1` = `0x10` (`BT_TAG`), bytes `2..49` = 47-byte common block, bytes `73..77` = little-endian IEEE 802.3 CRC-32 computed over `[0xA2, 0x31, payload[0..73]]`.
- **Adaptive triggers (`11` bytes each):** Modes `0x05` (`Off`), `0x21` (`Feedback` / 10-zone resistance packed as 10-bit active mask + 3-bit strengths `0..8`), `0x25` (`Weapon` resist/break), and `0x26` (`Vibration` 1–255 Hz + amplitude `1..8`).
- **Bluetooth HD haptics report `0x32` (`141` data bytes):** Streams **32 stereo signed 8-bit PCM frames at `3000 Hz`** per report (16:1 decimation from the 48 kHz synthesizer, 512 frames per packet), prefixed by header `[0x91, 0x07, 0xFE, 0, 0, 0, 0, 0xFF]` and sample header `[0x92, 0x40]`, finished with the same `0xA2`-seeded IEEE CRC-32.
- **USB 48 kHz 4-channel voice-coil HD haptics (`--features audio`):** Over USB, DualSense exposes a 4-channel 48 kHz audio output endpoint where channels `0`/`1` drive the speaker/headset and channels **`2`/`3`** drive the left and right voice-coil haptic actuators directly (`ffb_core::audio` + `ffb_core::haptics`).

---

## Open Questions

Hardware readouts from owners help promote `single`, `derived`, and `conflict` rows to `confirmed`:

| Hardware | Open question |
| :-- | :-- |
| Logitech G25, G27 | Shifter gear buttons (`b8`–`b13` vs `b12`–`b17`), reverse (`b14` vs `b22`), and pedal axis capture |
| Logitech G PRO (`c269`), RS50 (`c274`) | Whether Chrome exposes wheel/pedal axes in PlayStation mode |
| Logitech G923 Xbox (`c26e`) | Full button capture beyond `b4`/`b5` and `b11`–`b23` |
| Thrustmaster TS-XW (`b692`) | Brake and clutch assignment (`Y` vs `Slider`) |
| Thrustmaster T598 (`b6a1`), T818, T-LCM | `Gamepad.id` and full axis/button readouts |
| Thrustmaster TH8A / TH8S (`b660`) | Sequential mode direction (`b8` up vs down) |
| Fanatec base pedals | Exact assignment of `Y`, `Z`, `Rz`, `Slider`, and `Dial` on DD bases |
| Simagic | Base-attached rim button map, base pedal axes, and P1000 individual axis roles |
| Asetek, Cammus, Conspit, PXN, VRS, Heusinkveld | Remaining rim/pedal USB IDs and button maps |
| Safari & Firefox macOS | Safari Gamepad API behaviour; Firefox macOS hat rest value |

---

## Sources

Only factual data (USB IDs, button/axis numbers, and documented wire protocols) was drawn from these references; no GPL code was copied.

### Browsers, kernel, and libraries

| Source | URL | Licence |
| :-- | :-- | :-- |
| Chromium `device/gamepad/` & `services/device/hid/` | https://source.chromium.org/chromium/chromium/src/+/main:device/gamepad/ | BSD-3-Clause |
| Firefox `dom/gamepad/` | https://searchfox.org/mozilla-central/source/dom/gamepad/ | MPL-2.0 |
| Linux kernel (`drivers/hid/`: `hid-ids.h`, `hid-lg4ff.c`, `hid-logitech-hidpp.c`, `hid-playstation.c`, `hid-thrustmaster.c`, `hid-universal-pidff.c`, `usbhid/hid-pidff.c`, `xpad.c`) | https://github.com/torvalds/linux/tree/master/drivers/hid | GPL-2.0 |
| SDL (`SDL_joystick.c`, `SDL_dinputhaptic.c`, `controller_list.h`) | https://github.com/libsdl-org/SDL | Zlib |
| SDL_GameControllerDB | https://github.com/mdqinc/SDL_GameControllerDB | Zlib |
| Microsoft DirectX-SDK `FFConst` sample | https://github.com/walbourn/directx-sdk-samples | MIT |
| usb.ids | http://www.linux-usb.org/usb.ids | GPL-2.0-or-later or BSD-3-Clause |

### Drivers, tools, and hardware captures

| Source | URL | Licence |
| :-- | :-- | :-- |
| DualSense Trigger Effect Generator (John "Nielk1" Klein) | https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db | MIT |
| new-lg4ff | https://github.com/berarma/new-lg4ff | GPL-2.0 |
| oversteer | https://github.com/berarma/oversteer | GPL-3.0 |
| logitech-rs50-linux-driver | https://github.com/mescon/logitech-rs50-linux-driver | GPL-2.0 |
| g920-mac | https://github.com/erikg/g920-mac | GPL-2.0 |
| rp-wheel-bridge | https://github.com/ghj1214kr/rp-wheel-bridge | Apache-2.0 or MIT |
| lgff_wheel_adapter | https://github.com/sonik-br/lgff_wheel_adapter | GPL-3.0 |
| wheel-adapter | https://github.com/jfedor2/wheel-adapter | MIT |
| LogiWheelHost | https://github.com/botsofcog/LogiWheelHost | MIT |
| locktolock | https://github.com/lngforgotten/locktolock | MIT |
| pxn-g29-bridge | https://github.com/dougneves/pxn-g29-bridge | MIT |
| rustyAC | https://github.com/thesupersupersigma/rustyAC | Apache-2.0 |
| rs50_th8a | https://github.com/lukily89757/rs50_th8a | MIT |
| hid-tmff2 / hid-tminit | https://github.com/Kimplul/hid-tmff2 , https://github.com/Kimplul/hid-tminit | GPL-3.0 / GPL-2.0 |
| tmdrv | https://github.com/her001/tmdrv | GPL-3.0 |
| t150_driver | https://github.com/scarburato/t150_driver | GPL-2.0 |
| crossover-wheel | https://github.com/renaudallard/crossover-wheel | BSD-2-Clause |
| my-linux-t248r-panel | https://github.com/Tapuuk/my-linux-t248r-panel | MIT |
| actools | https://github.com/gro-ove/actools | MS-PL |
| hid-fanatecff | https://github.com/gotzl/hid-fanatecff | GPL-2.0 |
| FanaBridge | https://github.com/kelchm/FanaBridge | MIT |
| simagic-ff | https://github.com/JacKeTUs/simagic-ff | GPL-2.0 |
| fx-unleashed | https://github.com/fxunleashed/fx-unleashed | GPL-3.0 |
| pedal-curve-lab | https://github.com/fredmayor88/pedal-curve-lab | AGPL-3.0 |
| monocoque | https://github.com/Spacefreak18/monocoque | GPL-3.0 |
| sc-api (Simucube) | https://github.com/Simucube/sc-api | MIT |
| asetek_wheelbase_cli | https://github.com/moonrail/asetek_wheelbase_cli | MIT |
| fh6-cammus-c5 | https://github.com/d4g/fh6-cammus-c5 | Unlicense |
| conspit-linux-configurator | https://github.com/juliscreudo/conspit-linux-configurator | GPL-3.0 |
| OpenFFBoard | https://github.com/Ultrawipf/OpenFFBoard | MIT |
| vrs-config | https://github.com/ansega81/vrs-config | MIT |
| OpenPedalControl | https://github.com/IIPoliII/OpenPedalControl | MIT |
| universal-pidff / linux-steering-wheels | https://github.com/JacKeTUs/universal-pidff , https://github.com/JacKeTUs/linux-steering-wheels | GPL-2.0 |
| pxn-v10-pro-tuner-mac | https://github.com/NEXSTEAD-GAMES/pxn-v10-pro-tuner-mac | MIT |
| SimRig | https://github.com/Adiakys/SimRig | GPL-3.0 |

### Manufacturer documentation

- MOZA Racing integration notes
- Simucube 2 developer documentation & Granite Devices USB interface wiki (`docs.simucube.com`, `granitedevices.com`)
- Fanatec manuals & pedal FAQ (GT DD Pro, ClubSport DD+, GT DD Extreme, ClubSport Formula V3, Podium Button Module Endurance)
- Thrustmaster KB 1780 (Advanced Mode Racer), T818 / TH8S product pages, SF1000 firmware guide
- Simagic P1000, GT Neo, and GT1 user manuals
