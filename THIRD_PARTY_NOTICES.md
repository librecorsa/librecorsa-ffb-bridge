# Third-party notices

`librecorsa-ffb-bridge` is under the [MIT License with a credit condition](LICENSE). The notices below belong to other people and keep their own terms.

This file records copyright notices and protocol/hardware references used in the library and documentation. All driver implementations in this repository were written cleanly in Rust from documented protocol specifications, USB descriptors, and hardware captures; no copyleft source code is copied.

## Adaptive-trigger effect encodings (MIT)

The Sony DualSense / DualSense Edge adaptive-trigger effect encodings (`crates/ffb-core/src/dualsense.rs`: `Feedback`, `Zones`, `Vibration`, and `Weapon` modes) follow the [**DualSense trigger effect generator**](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db) (revision 6) by **John "Nielk1" Klein**, licensed under the MIT License:

```text
MIT License

Copyright (c) 2021-2022 John "Nielk1" Klein

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Protocol specifications and open-source hardware references

Factual protocol layouts, USB vendor/product ID tables, and OS quirk documentation were compiled from the following public specifications, drivers, and community resources (no source code copied):

| Reference | URL | Scope |
| :-- | :-- | :-- |
| USB HID Physical Interface Device (PID) 1.0 | https://www.usb.org/document-library/device-class-definition-pid-10 | Standard USB HID force-feedback descriptors and report formats |
| Microsoft DirectInput `FFConst` sample | https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ee417563(v=vs.85) | Windows DirectInput 8 constant-force effect setup |
| SDL (`SDL_dinputhaptic.c`, `SDL_joystick.c`, `controller_list.h`) | https://github.com/libsdl-org/SDL (Zlib) | DirectInput cooperative-level handling and USB wheel/gamepad IDs |
| Linux kernel `hid-playstation` | https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c (GPL-2.0) | DualSense USB `0x02`, Bluetooth `0x31` CRC-32 (`0xA2`), feature `0x20` layout |
| Linux kernel `hid-lg4ff` & `hid-logitech-hidpp` | https://github.com/torvalds/linux/tree/master/drivers/hid (GPL-2.0) | Classic Logitech 7-byte FFB/LED/range protocol and HID++ feature `0x8123` |
| Linux kernel `hid-pidff` & `hid-universal-pidff` | https://github.com/torvalds/linux/tree/master/drivers/hid (GPL-2.0) | Generic HID PID initialization order and vendor quirks |
| `logitech-rs50-linux-driver` / `logitech-trueforce-linux-driver` by mescon | https://github.com/mescon/logitech-rs50-linux-driver (GPL-2.0) | Logitech RS50 / G PRO vendor interface (`0xFFFD`, 64-byte KF report `0x01`, stop `0x04`/arm `0x03`) |
| `new-lg4ff` & `oversteer` by berarma | https://github.com/berarma/new-lg4ff / https://github.com/berarma/oversteer | Logitech G923 PlayStation PC-mode ID, rev LEDs, and wheel ID tables |
| `hid-tmff2` & `hid-tminit` by Kimplul | https://github.com/Kimplul/hid-tmff2 / https://github.com/Kimplul/hid-tminit | Thrustmaster belt-base ranges, report sizes, and mode-switch tables |
| `hid-fanatecff` by gotzl & `FanaBridge` by kelchm | https://github.com/gotzl/hid-fanatecff / https://github.com/kelchm/FanaBridge | Fanatec USB IDs, button maps, and system-query protocol notes |
| `simagic-ff`, `universal-pidff`, `linux-steering-wheels` by JacKeTUs | https://github.com/JacKeTUs/linux-steering-wheels | Simagic, PXN, Asetek, VRS, and direct-drive quirk references |
| Chromium `device/gamepad/` & Firefox `dom/gamepad/` | https://source.chromium.org/ / https://searchfox.org/mozilla-central/ | Browser Gamepad API HID usage-to-axis and button numbering rules |

See [docs/WHEELS.md](docs/WHEELS.md#sources) for the full source bibliography covering every brand and hardware capture.
