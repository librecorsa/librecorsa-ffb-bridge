# Setting up the bridge

## Build it

You need [Rust](https://rustup.rs) 1.88 or newer.

```bash
cargo build --release
./target/release/librecorsa-ffb-bridge
```

On its own it listens on `ws://127.0.0.1:18500` and takes connections from pages on `localhost`, `127.0.0.1` and librecorsa.org. Any other site has to be named with `--origin`.

## Options

| Flag | Default | Description |
| :-- | :-- | :-- |
| `--port <n>` | `18500` (or `FFB_PORT`) | Loopback port on `127.0.0.1` for WebSocket and `GET /` status |
| `--device <substring>` | First FFB wheel | Case-insensitive substring match against device name/product |
| `--max <0..1>` | `1.0` (or `FFB_MAX`) | Hard torque cap as a fraction of full scale (e.g. `0.6` = 60%) |
| `--rate <Hz>` | `500` | Real-time force loop update rate (`60`–`1000` Hz) |
| `--direction <1\|0>` | `1` | DirectInput Cartesian direction vector: `1` (`+X`, required by MOZA) or `0` (legacy `FFConst`) |
| `--origin <url>` | Loopback + `librecorsa.org` | Allow an additional WebSocket `Origin` (repeatable; also `FFB_ALLOW_ORIGIN`) |
| `--allow-all-origins` | Off | Accept any `Origin` header (including missing); local development only |
| `--telemetry-host <ip>` | `127.0.0.1` (or `FFB_TELEMETRY_HOST`) | Destination IPv4 for UDP telemetry (`127.0.0.1` or private LAN `10.x` / `172.16–31.x` / `192.168.x`) |
| `--list` | — | Enumerate attached FFB devices with registry matches and exit |
| `--info` | — | Print detailed capabilities, protocol family, and quirks per device and exit |
| `--dump-devices` | — | Print the wheel database (`data/wheels.json`) and exit |
| `--dump-schema` | — | Print its JSON Schema and exit |
| `--dump-csv` | — | Print it as CSV and exit |
| `--dry-run` | Off | Record torque events in memory without touching physical hardware |
| `--telemetry-only` | Off | Relay UDP telemetry only without opening any wheel |
| `-V`, `--version` | — | Print version and exit |
| `-h`, `--help` | — | Print usage summary and exit |

## Notes for each system

### Windows (DirectInput 8)

- **WebHID coexistence (`ERROR_BUSY` / `0x800700AA`):** The bridge opens the wheel lazily on the first force sample or direction test and releases it automatically after **3 seconds** without force. This avoids fighting a browser tab using direct WebHID when idle. If another sim, vendor panel, or active WebHID tab holds exclusive access, the bridge reports `code: "busy"` and retries after **10 seconds** (or immediately on `{"t":"test"}`).
- **Hidden `WS_POPUP` window:** DirectInput exclusive background acquisition (`DISCL_EXCLUSIVE | DISCL_BACKGROUND`) rejects message-only (`HWND_MESSAGE`) windows on several wheel drivers. The RT loop creates and pumps a hidden top-level `WS_POPUP` window on the force thread itself.
- **MOZA & Simagic notes:** MOZA drivers emit zero torque when `rglDirection` is `0` — the bridge defaults to `--direction 1` (`+X`). Simagic Alpha EVO bases may return `ERROR_BUSY` on `SetProperty(DIPROP_AUTOCENTER)` while accepting constant force normally; optional property refusals are logged as non-fatal notes.

### macOS (IOKit HID)

- **Supported protocols:** Logitech RS50 and G PRO direct-drive bases (vendor HID usage page `0xFFFD`, 64-byte report `0x01` KF stream — intentionally omitting the 68-packet TrueForce init so abnormal exit never locks the base), classic Logitech wheels (`lg4ff` 7-byte commands + rev LEDs), and standard USB HID PID wheels in PC mode.
- **Input Monitoring permission:** If macOS refuses to open the HID interface (`IOReturn 0xe00002e2` / `0xe00002c1`), grant your terminal or launcher access under **System Settings → Privacy & Security → Input Monitoring**, then restart the bridge.
- **Thrustmaster on macOS:** Thrustmaster has no macOS driver, so bases remain on their start-up USB ID (e.g. `044f:b65d`) until a mode-switch tool sends USB control request `83` (see [WHEELS.md](WHEELS.md#start-up-ids-and-mode-switching)).

### Linux (`evdev` & `udev`)

- **Non-root device permissions:** Linux `/dev/input/event*` and `/dev/hidraw*` nodes are typically `root:input` without write permission for regular users, which blocks `FF_CONSTANT` uploads (`EACCES`). Install the bundled `udev` rules file (explicit `VID:PID` rules covering all supported bases, peripherals, and Sony DualSense/DS4 USB + Bluetooth nodes without touching unrelated devices on shared vendor IDs):

  ```bash
  sudo install -m 0644 contrib/99-racing-wheels.rules /etc/udev/rules.d/99-racing-wheels.rules
  sudo udevadm control --reload-rules && sudo udevadm trigger
  ```

  Then replug your wheel.
- **Kernel drivers:** Standard HID PID wheels use mainline `hid-pidff` / `hid-universal-pidff`. Classic Logitech wheels use `hid-lg4ff` (or out-of-tree `new-lg4ff`), Thrustmaster wheels use `hid-tminit` + `hid-tmff2`, Fanatec uses `hid-fanatecff`, and Simagic uses `simagic-ff`.
- **Optional DualSense USB audio haptics (`--features audio`):** Enabled separately so cross-compiles and headless Linux builds need no ALSA headers. To compile with 48 kHz DualSense audio haptics on Linux:

  ```bash
  sudo apt-get install libasound2-dev   # Debian / Ubuntu
  cargo build --release --features audio
  ```
