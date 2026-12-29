# The wheel database

USB ids, button and pedal layouts, force-feedback protocols and quirks of racing wheels, pedals, shifters, handbrakes, rims and Sony controllers, as files any language can read. [WHEELS.md](WHEELS.md) is the same hardware in prose, with sources.

| File | What it is |
| :-- | :-- |
| [`data/wheels.json`](../data/wheels.json) | Everything |
| [`data/wheels.schema.json`](../data/wheels.schema.json) | Its JSON Schema (draft 2020-12) |
| [`data/wheels.csv`](../data/wheels.csv) | One line per device with the main columns, for spreadsheets |

All three are made from the Rust tables in [`crates/ffb-core/src/devices.rs`](../crates/ffb-core/src/devices.rs). Don't edit them by hand: a test compares them byte for byte.

The licence is in [LICENSE](../LICENSE). A product that uses the data and is made available to others must show its users the credit "Wheel support by LibreCorsa". The `credit` field carries the line.

## Fields

### Top level

| Field | Meaning |
| :-- | :-- |
| `credit` | The credit line the licence asks for |
| `version` | Version of the layout. The first number goes up when a field is removed, renamed or changes its meaning, the second when a field is added, the third when only rows change |
| `updated` | The day the data last changed, `YYYY-MM-DD` |
| `devices` | One row per USB vendor and product id (below) |
| `logitechClassic` | Wheels driven with the classic 7-byte commands: `productId`, `name`, `revLeds` (left out when false) |
| `logitechHidpp` | Wheels driven with HID++ feature `0x8123` |
| `logitechKf` | Direct-drive bases with the vendor force interface |
| `thrustmasterWheels` | Belt bases with the `hid-tmff2` commands: rotation range, `backend`, `reportBytes` |
| `thrustmasterStartup` | Product ids that need a mode switch first |
| `thrustmasterBridgeOnly` | Product ids driven through DirectInput only |
| `thrustmasterPid` | Product ids driven as plain HID PID |
| `sharedVendorIds` | Vendor ids several makers use: never match on these alone |
| `wheelMakerVendors` | Vendor ids only one sim-racing maker uses: an unlisted product under one is that maker's wheel gear |

The model tables list Logitech (`046d`) and Thrustmaster (`044f`) product ids only.

### A device

| Field | Values | Meaning |
| :-- | :-- | :-- |
| `vendorId`, `productId` | `0`–`65535` | USB ids. JSON numbers are decimal; the CSV writes four hex digits |
| `name` | text | A readable name. It may differ from the USB product string, so don't match on it |
| `kind` | `base`, `pedals`, `handbrake`, `shifter`, `rim`, `accessory`, `flight`, `gamepad` | What it is |
| `mode` | `pc`, `compatible`, `console`, `startup` | The mode this id stands for. `console` and `startup` ids take no force until switched |
| `drive` | `direct_drive`, `belt_gear`, `null` | How a wheel base drives the rim |
| `brand` | text | Maker, from the ids |
| `source` | `known`, `docs`, `gamepad` | The table the row comes from. Only `known` rows carry layouts |
| `confidence` | `confirmed`, `single`, `unclear`, `null` | For `docs` and `gamepad` rows: how well the row is supported. `null` on `known` rows |
| `ffb.protocol` | see below | How force feedback reaches it |
| `buttons` | `{ "action": index }` | Buttons to bind on first set-up. The index is the browser Gamepad API's, from 0. The actions are LibreCorsa's: `shiftUp`, `shiftDown`, `mfdUp` and so on |
| `hatDpad` | boolean | The d-pad is a hat switch |
| `pedals` | `throttle`, `brake`, `clutch`, `rest`, or `null` | Gamepad API axis indices in Chrome and Edge on Windows and macOS. `rest` is the value of a released pedal, `-1` or `1`. `clutch` is `null` when none is documented |
| `quirks` | object | Below |

Layouts are what the sources say, not something I have checked on each device.

`ffb.protocol`:

| Value | Meaning | Extra fields |
| :-- | :-- | :-- |
| `hidPid` | The USB HID force-feedback standard | |
| `logitechClassic` | Logitech's 7-byte commands | `revLeds` |
| `logitechHidpp` | Logitech HID++ 2.0 | |
| `logitechKf` | Logitech direct-drive vendor interface | |
| `thrustmaster` | Thrustmaster belt-base commands | `backend` (`t300rs` or `t248`), `reportBytes` |
| `directInputOnly` | Only the maker's Windows driver knows how | |
| `needsModeSwitch` | Takes no force until it changes mode | |
| `sonyPad` | DualSense or DualShock: rumble and triggers | |
| `none` | No force feedback | |

`quirks`:

| Field | Meaning |
| :-- | :-- |
| `needsPlusXDirection` | DirectInput: the direction must be `+X` (`1`), or there is no force |
| `autocenterBusyIsNote` | DirectInput: refusing to turn centring off is not a failure |
| `polarityReportedInverted` | A player saw it pull the wrong way. Offer a direction test; don't flip it by default |
| `sharedVendorId` | Match the full pair of ids |
| `ambiguousId` | One pair of ids covers more than one device |
| `rimOnOwnUsb` | The rim's buttons arrive on a separate device |
| `highTorqueMode` | Full force needs a mode enabled after power-up |
| `powerSavingMode` | Force feedback can switch off for a while |
| `periodicAsSine` | Linux plays periodic effects as sine waves |
| `pidSelectorOrder` | The order the maker's Windows driver declares its HID PID selectors in, as usage ids, or `null` ([why it matters](WHEELS.md#pid-selector-order-under-thrustmasters-windows-driver)) |
| `modeSwitchValues` | Thrustmaster: values for USB control request 83, in order |
| `notes` | The same in sentences |

## Looking a device up

Match both ids. For an unlisted product id, `wheelMakerVendors` says whether the vendor makes only wheel gear.

### JavaScript

```js
import { readFileSync } from "node:fs";

const db = JSON.parse(readFileSync("data/wheels.json", "utf8"));

function lookup(vendorId, productId) {
  const device = db.devices.find((d) => d.vendorId === vendorId && d.productId === productId);
  if (device) return device;
  const maker = db.wheelMakerVendors.find((m) => m.vendorId === vendorId);
  return maker ? { brand: maker.brand } : null;
}

console.log(lookup(0x046d, 0xc24f).name); // G29
console.log(lookup(0x346e, 0x7777)); // { brand: 'moza' }
```

In a browser, a `Gamepad.id` or a WebHID `HIDDevice` gives you the two ids. `HIDDevice.vendorId` and `productId` are the numbers to pass.

### Python

```python
import json

with open("data/wheels.json", encoding="utf-8") as f:
    db = json.load(f)

devices = {(d["vendorId"], d["productId"]): d for d in db["devices"]}

print(devices[(0x046D, 0xC24F)]["name"])            # G29
print(devices[(0x346E, 0x0002)]["ffb"]["protocol"])  # hidPid
```

With the CSV, keep the ids as text: a spreadsheet may read an id like `0e10` as a number.

```python
import csv

with open("data/wheels.csv", newline="", encoding="utf-8") as f:
    bases = [row for row in csv.DictReader(f) if row["kind"] == "base"]
```

### Rust

```rust
use ffb_core::devices::{self, Identified};

match devices::identify(0x046d, 0xc24f, "G29 Driving Force Racing Wheel") {
    Identified::Listed(device) => println!("{}", device.name),
    Identified::ByName(guess) => println!("unlisted, looks like {:?}", guess.brand),
    Identified::ByMaker(brand) => println!("unlisted {brand:?} gear"),
    Identified::Unknown => println!("unknown"),
}
```

## Adding a wheel

1. Read both ids from the device: Device Manager → Hardware Ids on Windows, `lsusb` on Linux, System Information → USB on macOS. Note the mode the wheel is in: many have another id per mode.
2. Add the row in [`devices.rs`](../crates/ffb-core/src/devices.rs): `KNOWN_DEVICES` when you have the layout or the maker's word for the id, `DOC_DEVICES` with a `confidence` when it rests on less.
3. Say where the fact comes from in [WHEELS.md](WHEELS.md), and add the row to its table.
4. For a wheel base, add its udev rule to [`contrib/99-racing-wheels.rules`](../contrib/99-racing-wheels.rules).
5. Set `DATABASE_UPDATED` (and `DATABASE_VERSION`) in [`database.rs`](../crates/ffb-core/src/database.rs).
6. Write the files again and run the tests:

```sh
cargo run -p librecorsa-ffb-bridge -- --dump-devices > data/wheels.json
cargo run -p librecorsa-ffb-bridge -- --dump-schema > data/wheels.schema.json
cargo run -p librecorsa-ffb-bridge -- --dump-csv > data/wheels.csv
cargo test --workspace
```

A test counts the rows of `KNOWN_DEVICES`; raise the number with your row.

Only add what the hardware or a source shows. Don't copy code from a driver: ids, byte layouts and timings are enough.
