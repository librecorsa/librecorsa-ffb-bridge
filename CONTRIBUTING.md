# Contributing

The most useful thing you can send is a wheel: how yours shows up, and whether the force works on it.

## Tell me about your wheel

Open an issue with:

1. What `librecorsa-ffb-bridge --info` prints, and your operating system.
2. The mode the wheel is in (PC, compatibility, console) and the rim that's fitted.
3. Whether the direction test pulls right first, then left.
4. If you can, the button and axis numbers your browser shows for it. [This page](https://hardwaretester.com/gamepad) lists them.

If you'd rather change the code yourself, the table is in `crates/ffb-core/src/devices.rs`, with the sources in [docs/WHEELS.md](docs/WHEELS.md).

## Changing code

```bash
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# After a change in devices.rs, write the data files again
cargo run --bin librecorsa-ffb-bridge -- --dump-devices > data/wheels.json
cargo run --bin librecorsa-ffb-bridge -- --dump-schema > data/wheels.schema.json
cargo run --bin librecorsa-ffb-bridge -- --dump-csv > data/wheels.csv
```

A test compares the data files and the Linux rules with the code, so a forgotten one shows up.

Two things I'm strict about:

- **Safety.** Anything that touches the force has to keep the limit on how fast it grows, the 150 ms stop, and the zero on every way out: closing, crashing, Ctrl+C.
- **Where code comes from.** Don't copy code from GPL drivers or from a maker's software. Reading them for facts (ids, report layouts) is fine. Say where a fact comes from.

## Licence

What you send comes under the same licence as the rest: [MIT with a credit condition](LICENSE).
