<div align="center">

<a href="https://librecorsa.org"><img src="media/banner.jpg" alt="Force feedback bridge by LibreCorsa" width="100%" /></a>

<p>
  <a href="../../releases/latest"><b>Download</b></a>
  &nbsp;·&nbsp;
  <a href="#quick-start">Quick start</a>
  &nbsp;·&nbsp;
  <a href="docs/PROTOCOL.md">Protocol</a>
  &nbsp;·&nbsp;
  <a href="docs/SETUP.md">Setup</a>
  &nbsp;·&nbsp;
  <a href="docs/WHEELS.md">Wheels</a>
  &nbsp;·&nbsp;
  <a href="docs/DATABASE.md">Database</a>
  &nbsp;·&nbsp;
  <a href="#credit-librecorsa">Credit rule</a>
  &nbsp;·&nbsp;
  <a href="https://librecorsa.org">Play LibreCorsa</a>
  &nbsp;·&nbsp;
  <a href="https://discord.gg/hCZCvsksgH">Discord</a>
</p>

<p>
  <img alt="Windows, macOS and Linux" src="https://img.shields.io/badge/runs%20on-Windows%20·%20macOS%20·%20Linux-F5F7FA?labelColor=08090D" />
  <img alt="Rust 1.88" src="https://img.shields.io/badge/Rust-1.88-FF2A3C?labelColor=08090D&logo=rust&logoColor=white" />
  <img alt="500 Hz force loop" src="https://img.shields.io/badge/force%20loop-500%20Hz-00E5FF?labelColor=08090D" />
  <a href="LICENSE"><img alt="MIT licence with a credit condition" src="https://img.shields.io/badge/licence-MIT%20%2B%20credit-CCFF00?labelColor=08090D" /></a>
  <a href="https://buymeacoffee.com/alpyalayg"><img alt="Buy me a coffee" src="https://img.shields.io/badge/buy%20me%20a%20coffee-alpyalayg-FFDD00?labelColor=08090D&logo=buymeacoffee&logoColor=white" /></a>
</p>

</div>

This is the force feedback part of [LibreCorsa](https://librecorsa.org), the racing sim I make that runs in your browser. It works without the game, so you can use it for your own.

There are three things in here:

| | |
| :-- | :-- |
| **The bridge** | A small program that runs next to your game. A web page or any other program sends it a number over a WebSocket, and it turns the wheel, 500 times a second. |
| **`ffb-core`** | The Rust library under it, for a native game that wants to drive the wheel itself. It also does DualSense triggers and haptics. Add it with `cargo add ffb-core`; [its page](https://crates.io/crates/ffb-core) has an example. |
| **The wheel database** | USB ids, button and pedal layouts, force feedback protocols and quirks of 177 devices from 21 makers: 114 wheel bases, and pedals, shifters, handbrakes and rims. As [JSON](data/wheels.json) and [CSV](data/wheels.csv), for any language. |

If your game runs in Chrome or Edge, you may not need a program at all: [webhid-wheels](https://github.com/librecorsa/webhid-wheels) drives many wheels straight from the page.

## Quick start

[Download the zip](../../releases/latest) for your system, unpack it, open a terminal in its folder and run:

```bash
./librecorsa-ffb-bridge --max 0.3
```

The programs aren't signed, so your system asks before it runs one. On Windows, choose *More info*, then *Run anyway*. On a Mac, run `xattr -d com.apple.quarantine librecorsa-ffb-bridge` once. On Linux, your user needs [access to the wheel](docs/SETUP.md#linux-evdev--udev) first.

If you have [Rust](https://rustup.rs) 1.88 or newer, you can also get it from [crates.io](https://crates.io/crates/librecorsa-ffb-bridge):

```bash
cargo install librecorsa-ffb-bridge
librecorsa-ffb-bridge --max 0.3
```

`--max 0.3` keeps the wheel at 30 % of its strength. Leave it there until you know which way it pulls.

Then, in your page:

```js
const bridge = new WebSocket("ws://127.0.0.1:18500");

bridge.onmessage = ({ data }) => console.log(JSON.parse(data)); // which wheel, and whether it's ready

// Every frame. -1 is full force to the left, 1 is full force to the right.
function setForce(force) {
  if (bridge.readyState === WebSocket.OPEN) bridge.send(JSON.stringify({ t: "f", f: force }));
}

// Pulls gently to the right, then to the left
const testDirection = () => bridge.send(JSON.stringify({ t: "test" }));
```

Pages on `localhost` can connect straight away. A page on your own site needs its address on the list: `--origin https://your-game.example`. A program that isn't a web page has to send the header `Origin: http://localhost` when it connects.

The bridge can also shake the wheel over kerbs, pulse it with the ABS, set the rotation of older Logitech wheels and pass telemetry on to a dashboard. All of that is in [the protocol](docs/PROTOCOL.md).

## Which wheels work

| System | How it drives them |
| :-- | :-- |
| Windows | DirectInput, so any wheel whose driver supports it: MOZA, Fanatec, Logitech, Thrustmaster, Simagic, Simucube, Asetek, VRS, Cammus, PXN and others |
| macOS | Wheels that follow the USB force feedback standard (HID PID), older Logitech wheels up to the G29 and G923 for PlayStation, and the Logitech G PRO and RS50 |
| Linux | Whatever the kernel driver of your wheel offers. You need [one rules file](docs/SETUP.md#linux-evdev--udev) so it runs without root |

`librecorsa-ffb-bridge --list` shows what it finds on your computer. [WHEELS.md](docs/WHEELS.md) has every device, with where each fact comes from.

Most of this comes from specifications and drivers, not from wheels on my desk. The tests run against pretend devices. If you try it on yours, tell me how it went: that's the most useful thing you can send.

## The database on its own

```js
import data from "./data/wheels.json" with { type: "json" };

const wheel = data.devices.find((d) => d.vendorId === 0x346e && d.productId === 0x0002);
wheel.name;          // the model
wheel.ffb.protocol;  // "hidPid"
wheel.buttons;       // { shiftUp: 13, shiftDown: 12, … }
```

[DATABASE.md](docs/DATABASE.md) explains every field and has examples in Python and Rust.

## Safety

A direct drive wheel is strong enough to hurt your hands. The bridge limits how fast the force can grow, lets go when no new force comes for 150 ms, and releases the wheel after 3 seconds without one. It also zeroes the wheel when it closes or crashes, as far as the system lets it.

Still, start with a low `--max`, keep your thumbs off the spokes for the first test, and know where the power switch is.

## Credit LibreCorsa

You can use this for anything, also in something you sell. There is one rule: **your website, game or app has to show its users where the wheel support comes from.**

<a href="https://librecorsa.org"><img src="media/wheel-support-by-librecorsa.svg" alt="Wheel support by LibreCorsa" height="48" /></a>

Put this badge or this line where you show your credits, for example on your About page:

```html
Wheel support by <a href="https://librecorsa.org">LibreCorsa</a>
```

If you have no such page, put it in the footer of your website or at the top of your documentation. One credit is enough, also if you use webhid-wheels too. The badge comes [for dark](media/wheel-support-by-librecorsa.svg) and [light](media/wheel-support-by-librecorsa-on-light.svg) pages and [in one colour](media/wheel-support-by-librecorsa-mono.svg).

This applies to the bridge, the library and the database. The exact words are in the [LICENSE](LICENSE): MIT with this one condition added.

## Support my work

This is free, and so is the game it comes from. If it saved you some work, you can [buy me a coffee](https://buymeacoffee.com/alpyalayg). You don't have to.

## More

- [CONTRIBUTING.md](CONTRIBUTING.md): add your wheel, or fix something
- [CREDITS.md](CREDITS.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md): whose work this builds on
- [LibreCorsa](https://librecorsa.org), [its code](https://github.com/librecorsa/librecorsa), [Discord](https://discord.gg/hCZCvsksgH) and [r/librecorsa](https://www.reddit.com/r/librecorsa/)

From [LibreCorsa](https://librecorsa.org), created by [Velosoft Studios](https://velosoft.dev).

Wheel and brand names belong to their makers, who have no part in this project.
