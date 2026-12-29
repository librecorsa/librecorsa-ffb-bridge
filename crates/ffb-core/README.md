# ffb-core

Drives the force feedback of a racing wheel from a native game, 500 times a second. It's the library under the [force feedback bridge](https://github.com/librecorsa/librecorsa-ffb-bridge) of [LibreCorsa](https://librecorsa.org), the racing sim I make.

| System | How it drives the wheel |
| :-- | :-- |
| Windows | DirectInput |
| macOS | IOKit: the USB force feedback standard (HID PID), older Logitech wheels, the Logitech G PRO and RS50 |
| Linux | evdev, through the kernel driver of the wheel |

It also has the USB ids, button layouts and quirks of 177 devices, and it does DualSense triggers and haptics.

## Example

```rust,no_run
use std::time::Duration;

use ffb_core::backend::{self, BackendError, DeviceFilter, OpenOptions};
use ffb_core::engine::{Engine, EngineConfig};
use ffb_core::ring::{FfbSample, ffb_ring};

fn main() -> std::io::Result<()> {
    let (mut forces, ring) = ffb_ring(64);

    // Opens the first wheel it finds, on the thread that drives it
    let open = || {
        let system = backend::native().ok_or_else(|| BackendError::Unsupported("No force feedback here".into()))?;
        system.open(&DeviceFilter::default(), &OpenOptions::default())
    };

    // 0.3 keeps the wheel at 30 % of its strength
    let wheel = Engine::spawn_opening(open, ring, EngineConfig::in_process(0.3))?;

    // Your physics loop: -1 is full force to the left, 1 is full force to the right
    for _ in 0..1000 {
        forces.push(FfbSample::force(0.2, 0.0, 0.0));
        std::thread::sleep(Duration::from_millis(2));
    }

    // Lets go of the wheel, then says what happened
    let (_, events) = wheel.join();
    println!("{events:?}");
    Ok(())
}
```

`FfbSample::force` takes the force, the kerb rumble and the ABS pulse. To try your code without a wheel, use `backend::dry_run`.

The `audio` feature adds DualSense haptics over USB audio. On Linux it needs the ALSA headers (`libasound2-dev`).

## Safety

A direct drive wheel is strong enough to hurt your hands. The library limits how fast the force can grow, and zeroes the wheel when you close it or when no new force comes for 50 ms. Still, start with a low limit and know where the power switch is.

Most of this comes from specifications and drivers, not from wheels on my desk. If you try it on yours, [tell me how it went](https://github.com/librecorsa/librecorsa-ffb-bridge/issues).

## Credit LibreCorsa

You can use this for anything, also in something you sell. There is one rule: your game or app has to show its users this line, for example in its credits, with a link to https://librecorsa.org:

> Wheel support by LibreCorsa

The exact words are in the [licence](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/LICENSE): MIT with this one condition added. The notices of other people's work are in [THIRD_PARTY_NOTICES.md](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/THIRD_PARTY_NOTICES.md).
