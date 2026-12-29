# Credits

`librecorsa-ffb-bridge` was created by **Alp Yalay** and **LibreCorsa contributors** as the standalone force-feedback engine, local WebSocket bridge, and racing wheel hardware reference extracted from [LibreCorsa](https://github.com/librecorsa/librecorsa).

## Licensing

Copyright (c) 2026 Alp Yalay and LibreCorsa contributors.

Code and documentation are under the [MIT License with a credit condition](LICENSE). A product that uses them and is made available to others must show its users this credit: "Wheel support by [LibreCorsa](https://librecorsa.org)". The full terms are in [LICENSE](LICENSE).

## Acknowledgments

- **John "Nielk1" Klein** — DualSense adaptive-trigger effect encodings ([DualSense trigger effect generator](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db), revision 6, MIT License).
- **mescon** — protocol documentation for the Logitech RS50 / G PRO direct-drive constant-force ("KF") vendor interface (`logitech-rs50-linux-driver` / `logitech-trueforce-linux-driver`).
- **Linux kernel HID maintainers & community driver authors** — `hid-playstation`, `hid-lg4ff`, `hid-logitech-hidpp`, `hid-pidff`, `hid-universal-pidff`, `berarma` (`new-lg4ff`, `oversteer`), `Kimplul` (`hid-tmff2`, `hid-tminit`), `gotzl` (`hid-fanatecff`), `JacKeTUs` (`simagic-ff`, `universal-pidff`, `linux-steering-wheels`), `Ultrawipf` (`OpenFFBoard`), and every hardware owner who captured descriptors and button readouts.
- **SDL & Microsoft DirectInput documentation** — canonical DirectInput 8 constant-force and cooperative-level practices.

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for full license texts and [docs/WHEELS.md](docs/WHEELS.md#sources) for the complete hardware bibliography.
