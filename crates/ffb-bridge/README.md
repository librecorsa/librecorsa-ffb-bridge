# LibreCorsa force feedback bridge

A small program that runs next to your game. A web page or any other program sends it a number over a WebSocket, and it turns your racing wheel, 500 times a second. It works on Windows, macOS and Linux. It's part of [LibreCorsa](https://librecorsa.org), the racing sim I make that runs in your browser.

```bash
cargo install librecorsa-ffb-bridge
librecorsa-ffb-bridge --max 0.3
```

`--max 0.3` keeps the wheel at 30 % of its strength. Leave it there until you know which way it pulls. On Linux, your user needs [access to the wheel](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/docs/SETUP.md#linux-evdev--udev) first.

Then, in your page:

```js
const bridge = new WebSocket("ws://127.0.0.1:18500");

bridge.onmessage = ({ data }) => console.log(JSON.parse(data)); // which wheel, and whether it's ready

// Every frame. -1 is full force to the left, 1 is full force to the right.
function setForce(force) {
  if (bridge.readyState === WebSocket.OPEN) bridge.send(JSON.stringify({ t: "f", f: force }));
}
```

Pages on `localhost` can connect straight away. A page on your own site needs its address on the list: `--origin https://your-game.example`.

- [The protocol](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/docs/PROTOCOL.md): kerbs, ABS, rotation, telemetry
- [Setup](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/docs/SETUP.md) and [the wheels it knows](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/docs/WHEELS.md)
- [Downloads](https://github.com/librecorsa/librecorsa-ffb-bridge/releases) for people without Rust
- [`ffb-core`](https://crates.io/crates/ffb-core), the library under it, for a native game
- [webhid-wheels](https://github.com/librecorsa/webhid-wheels), which drives many wheels straight from Chrome or Edge, without a program

## Safety

A direct drive wheel is strong enough to hurt your hands. The bridge limits how fast the force can grow and lets go when no new force comes for 150 ms. Still, start with a low `--max`, keep your thumbs off the spokes for the first test, and know where the power switch is.

Most of this comes from specifications and drivers, not from wheels on my desk. If you try it on yours, [tell me how it went](https://github.com/librecorsa/librecorsa-ffb-bridge/issues).

## Credit LibreCorsa

You can use this for anything, also in something you sell. There is one rule: your website, game or app has to show its users this line, for example on its About page, with a link to https://librecorsa.org:

> Wheel support by LibreCorsa

The exact words are in the [licence](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/LICENSE): MIT with this one condition added. The notices of other people's work are in [THIRD_PARTY_NOTICES.md](https://github.com/librecorsa/librecorsa-ffb-bridge/blob/main/THIRD_PARTY_NOTICES.md).
