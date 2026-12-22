# ok_soulcalibur2_pak_builder

Makes Soulcalibur II's game pak for [OpenKumite](https://github.com/openkumite/openkumite) from your own disc.

```sh
cargo run --release -- sc2 sc2.pak --sc2 "/path/to/Soulcalibur II.cue"
```

Open the pak with `openkumite sc2.pak`, or add it in the launcher. It holds data from your disc: keep it for your own use.

- `docs/`: [how to play](docs/soulcalibur2.md), [command line options](docs/options.md) and how the logic is built
- `game/`: the game's logic (rules, menus, modes, picture)
- `logic/`: the logic built as WASM, which goes into the pak; `sh build_logic.sh` builds it again
- `src/`: the pak builder. [ok_soulcalibur2_converter](https://github.com/openkumite/ok_soulcalibur2_converter) reads the disc

`sh check.sh` runs every check.
