# Bridge Wire Protocol & UDP Telemetry Specification

`librecorsa-ffb-bridge` exposes a single local server bound to `127.0.0.1:18500` (configurable via `--port` or `FFB_PORT`). It speaks:

1. **WebSocket** (`ws://127.0.0.1:18500/`) for low-latency force commands, direction tests, bridge status updates, and UDP telemetry forwarding.
2. **HTTP `GET /`** (`http://127.0.0.1:18500/`) for lightweight health/status polling without opening a WebSocket.

The protocol is 100% wire-compatible with LibreCorsa's browser client and desktop launcher, and open for any web simulator or companion app to adopt.

---

## Origin Allowlist & Security

Because the bridge listens on loopback (`127.0.0.1`), any webpage could otherwise connect to it unless the `Origin` header is validated on WebSocket upgrade:

- **Always allowed by default:**
  - Loopback origins: `http://localhost`, `http://localhost:<port>`, `http://127.0.0.1`, `http://127.0.0.1:<port>`, `http://[::1]`, `http://[::1]:<port>` (and `https://` variants).
  - LibreCorsa official origins: `https://librecorsa.org`, `https://www.librecorsa.org`.
- **Adding custom origins:** Pass `--origin <url>` (repeatable) or set `FFB_ALLOW_ORIGIN` (comma-, semicolon-, or whitespace-separated).
- **Normalisation (`protocol::normalise_origin`):**
  - Surrounding quotes, trailing slashes, URL paths/queries/fragments, and uppercase letters in scheme/host are normalised automatically.
  - Entries without a scheme default to `https://`.
  - Default ports (`:80` for `http`, `:443` for `https`) are stripped so `https://example.com:443/` matches `https://example.com`.
  - Non-`http`/`https` schemes, `null`, credentials (`user@host`), or invalid hosts are rejected and logged.
- **Refusal behaviour:** Any WebSocket upgrade whose `Origin` header is missing or not in the allowlist receives HTTP **`403 Forbidden`** (unless `--allow-all-origins` is explicitly enabled for local development).
- **Single-client ownership:** Only one WebSocket client owns the wheel at a time. When a second client connects, the previous client receives `{"type":"replaced"}` followed immediately by WebSocket Close frame **`1000`** (`reason: "replaced"`). Well-behaved clients must not auto-reconnect after receiving `replaced`.

---

## HTTP Status Endpoint (`GET /`)

Any non-WebSocket HTTP request to `/` returns `200 OK` with `Content-Type: application/json` and a flat status document:

```json
{
  "bridge": "librecorsa-ffb",
  "host": "launcher",
  "port": 18500,
  "ok": false,
  "device": null,
  "axes": 0,
  "error": null,
  "code": "waiting"
}
```

| Field | Type | Meaning |
| :-- | :-- | :-- |
| `bridge` | `"librecorsa-ffb"` | Fixed service identifier |
| `host` | `"launcher" \| "node"` | Bridge host flavour (`"launcher"` for this Rust binary) |
| `port` | `number` | TCP port the bridge is listening on |
| `ok` | `boolean` | `true` only when a force-feedback wheel is open and actively taking torque |
| `device` | `string \| null` | Active wheel name when open, else `null` |
| `axes` | `number` | Number of FFB axes (`1` for steering wheels, `0` when closed) |
| `error` | `string \| null` | Plain-English diagnostic message when not driving, else `null` |
| `code` | `BridgeCode` | Machine-readable state (see below) |

---

## WebSocket Messages

Every WebSocket frame is a UTF-8 JSON text object. Unknown or malformed frames are ignored without disconnecting.

### Client → Bridge

#### 1. Force frame (`"t": "f"`)

Sent at the browser's frame rate (typically 60–144 Hz) while actively driving:

```json
{ "t": "f", "f": 0.35, "k": 0.2, "a": 0.0 }
```

With optional physics sub-frames (replayed one per RT tick before holding `f`):

```json
{ "t": "f", "f": 0.38, "k": 0.1, "a": 0.0, "s": [0.31, 0.34, 0.36, 0.38] }
```

| Field | Type | Range | Meaning |
| :-- | :-- | :-- | :-- |
| `t` | `"f"` | required | Force sample message |
| `f` | `number` | `[-1.0, 1.0]` | Normalised steering torque (`+` pulls rim right, `-` pulls rim left; non-finite → `0`) |
| `k` | `number` | `[0.0, 1.0]` | Optional kerb vibration intensity (`36 Hz`; default `0`) |
| `a` | `number` | `[0.0, 1.0]` | Optional ABS pulsation intensity (`16 Hz` synthesis; default `0`) |
| `s` | `number[]` | optional, max 16 values | Optional physics sub-frame torque samples (`[-1.0, 1.0]`) played sequentially on consecutive RT ticks before settling on `f` |

On the first `"f"` frame when closed, the bridge lazily opens the wheel (subject to the 10-second retry cooldown after an error).

#### 2. Direction test (`"t": "test"`)

Triggers the built-in 2.3-second two-stage direction pulse (pull right, brief pause, pull left) at safe test magnitude, and bypasses the 10-second error retry cooldown:

```json
{ "t": "test", "inv": false }
```

| Field | Type | Meaning |
| :-- | :-- | :-- |
| `t` | `"test"` | Direction test command |
| `inv` | `boolean` | Optional (`false` default). When `true`, reverses polarity (pulls left first, then right) |

The bridge holds the wheel open for `8000 ms` (`TEST_HOLD_MS`) during and after a direction test so the pulse completes even if the client sends no force frames.

#### 3. UDP telemetry packet (`"t": "tel"`)

Forwards an arbitrary JSON object as a single UTF-8 UDP datagram to `<telemetry-host>:<port>`:

```json
{ "t": "tel", "port": 20790, "d": { "v": 1, "speedKmh": 248.3, "rpm": 11420, "gear": 6 } }
```

| Field | Type | Rules |
| :-- | :-- | :-- |
| `t` | `"tel"` | UDP telemetry forwarding message |
| `port` | `number` | Integer UDP port in `1024..=65535`; privileged or invalid ports are dropped |
| `d` | `object` | Non-null JSON object (`<= 8192` UTF-8 bytes serialized); oversized payloads are dropped |

#### 4. Wheel rotation (`"t": "range"`)

Asks for a steering rotation while the bridge has the wheel open, for example the car's steering lock:

```json
{ "t": "range", "deg": 540, "restore": 900 }
```

| Field | Type | Meaning |
| :-- | :-- | :-- |
| `t` | `"range"` | Rotation request |
| `deg` | `number` | Rotation to set, lock to lock, in degrees (`40..=3600`) |
| `restore` | `number` | The player's own rotation, put back when the bridge lets go of the wheel |

`{ "t": "range" }` asks for none. A message with only one of the two numbers, or with a number out of bounds, is ignored.

Only classic Logitech wheels take it (Driving Force GT, G25, G27, G29, G923 for PlayStation), on macOS (HID command) and on Linux (the `range` file of `hid-lg4ff`; your user needs write access to it). The value is clamped to `40..=900`. Other wheels, and every wheel on Windows, keep their own rotation: set it in the maker's software.

The status frame carries `rangeDeg` while a rotation is set. On Linux it is the value the driver reads back. A change while the wheel is open closes it first (zero force, then the old rotation back), and the next force frame opens it with the new one. The request ends when the page disconnects or is replaced. If the bridge process is killed, the wheel keeps the rotation it was given until it is set again or replugged.

### Bridge → Client

#### 1. Status update (`"type": "status"`)

Sent immediately upon WebSocket connection and pushed whenever wheel state transitions:

```json
{
  "type": "status",
  "host": "launcher",
  "ok": true,
  "device": "MOZA R9 Base",
  "axes": 1,
  "error": null,
  "code": "driving"
}
```

`rangeDeg` (number, degrees) is added while a rotation from a `range` message is set.

#### 2. Tab replacement (`"type": "replaced"`)

Sent to the previously connected client right before closing its socket with code `1000` (`"replaced"`):

```json
{ "type": "replaced" }
```

---

## `BridgeCode` State Machine & Timers

| `code` | `ok` | Meaning |
| :-- | :-- | :-- |
| `waiting` | `false` | Bridge is idle; wheel is closed (releasing OS handles for WebHID coexistence) and will open on the next `"f"` or `"test"` |
| `opening` | `false` | RT thread is currently opening and initialising the hardware backend |
| `driving` | `true` | Wheel is open and accepting 500 Hz force updates |
| `telemetryOnly` | `false` | Started with `--telemetry-only`; UDP telemetry relays normally and no wheel is ever opened |
| `busy` | `false` | Another program or active WebHID tab holds exclusive access (`0x800700AA` / `0x80070005` / `EBUSY` / `kIOReturnExclusiveAccess`) |
| `noWheel` | `false` | No matching force-feedback wheel is attached (or none matched `--device`) |
| `refused` | `false` | OS denied permission (macOS Input Monitoring, Linux `/dev/input/event*` `EACCES`, or Windows security refusal) |
| `lost` | `false` | Wheel disconnected or stopped responding while driving |
| `stopped` | `false` | Force loop stopped unexpectedly or exited |

### Lifecycle Timers

| Constant | Value | Behaviour |
| :-- | :-- | :-- |
| `HELPER_IDLE_MS` | `3000 ms` | Time after the last `"f"` message before the bridge zeroes torque and releases the wheel handle back to `waiting` |
| `TEST_HOLD_MS` | `8000 ms` | Hold window after `"t": "test"` so the 2.3 s pulse completes cleanly before idle release |
| `RETRY_AFTER_MS` | `10000 ms` | Cooldown after an open failure (`busy`, `noWheel`, `refused`, `lost`) before another `"f"` frame re-attempts opening (`"test"` retries immediately) |
| `WATCHDOG_MS` | `150 ms` | Without a new `"f"` message for this long, the force goes to zero, smoothly but within a few milliseconds |

When the active WebSocket client disconnects cleanly or drops, the bridge immediately commands zero torque (`FLAG_ZERO`) and releases the wheel on idle timeout.

---

## UDP Telemetry Relay & Packet Format

The bridge relays `"t": "tel"` payloads over UDP with strict safety guards:

- **Target host:** Defaults to `127.0.0.1`. Accepts private RFC 1918 LAN IPv4 addresses via `--telemetry-host` or `FFB_TELEMETRY_HOST` (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`) so you can stream to a tablet dashboard or second PC on your LAN. Public/routable IPs and invalid hosts are rejected and fall back to `127.0.0.1`.
- **Port range:** `1024..=65535` (recommended default `20790` to avoid colliding with binary F1 UDP listeners on `20777`).
- **Payload cap:** `8192` bytes (`MAX_UDP_BYTES`).
- **Rate cap:** Token bucket capped at **`120` datagrams/second** (`MAX_UDP_PER_SEC`), allowing 60 Hz or 120 Hz telemetry streams without flooding the LAN.

### Standard LibreCorsa `v: 1` Telemetry Packet (`TelemetryOutPacket`)

While the bridge forwards any JSON object, LibreCorsa emits a flat `v: 1` schema at 60 Hz (with four-element wheel arrays ordered `[FL, FR, RL, RR]`):

| Field | Type | Unit / Convention |
| :-- | :-- | :-- |
| `v` | `1` | Schema version |
| `car`, `track` | `string` | Vehicle and circuit identifiers |
| `t` | `number` | Milliseconds since page load |
| `speedKmh` | `number` | Ground speed (`km/h`) |
| `rpm`, `maxRpm` | `number` | Current engine speed and rev limit (`rpm`) |
| `gear` | `number` | `-1` = Reverse, `0` = Neutral, `1..8` = forward gears |
| `throttle`, `brake`, `clutch` | `number` | Pedal positions (`0..1`; `clutch = 1` engaged) |
| `steer` | `number` | Steering input (`-1..1`, `+` = right) |
| `gLat`, `gLon`, `gVert` | `number` | Lateral (`+` right), longitudinal (`+` forward), vertical (`+` up, `1` at rest) acceleration (`g`) |
| `yawRate`, `pitch`, `roll` | `number` | Angular velocity (`rad/s`) and chassis angles (`rad`) |
| `ersPct`, `boost`, `drs`, `aeroMode`, `fuelKg` | mixed | Hybrid SoC (`0..100`), override flag, DRS flag, active aero mode, fuel (`kg`) |
| `tyreTempC`, `tyrePsi`, `tyreWearPct`, `brakeTempC` | `number[4]` | Per-corner temperatures (`°C`), gauge pressure (`psi`), wear (`%`) |
| `wheelSlip`, `suspTravelMm`, `surface` | `[4]` | Slip ratio, suspension travel (`mm`), surface name per wheel |
| `lap`, `lapTimeMs`, `lastLapMs`, `bestLapMs`, `position`, `trackPos` | `number` | Timing and lap progress (`0..1`) |
| `kerb`, `offTrack`, `abs`, `tc` | `boolean` | Surface and assist intervention flags |
| `ffb`, `oversteerPct`, `understeerPct` | `number` | Normalised front-tyre steering torque (`-1..1`) and balance cues (`0..100`) |

### Quick Python UDP Listener

```python
import json, socket

sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
sock.bind(("127.0.0.1", 20790))
print("Listening on udp://127.0.0.1:20790 ...")

while True:
    data, _ = sock.recvfrom(8192)
    pkt = json.loads(data)
    print(f"{pkt.get('car')} | {pkt.get('speedKmh', 0):5.1f} km/h | G{pkt.get('gear', 0)} | {pkt.get('rpm', 0):5.0f} rpm")
```
