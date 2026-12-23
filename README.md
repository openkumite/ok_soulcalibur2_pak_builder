# ok_soulcalibur2_pak_builder

Makes Soulcalibur II's game pak for [OpenKumite](https://github.com/openkumite/openkumite) from your own disc.

[Download `soulcalibur2.builder`](https://github.com/openkumite/ok_soulcalibur2_pak_builder/releases/latest) and add it in OpenKumite (GAME DATA, GAME PAKS, ADD A PAK OR BUILDER), then choose your disc. Or make the pak from source:

```sh
sh build_logic.sh
cargo run --release -- sc2 sc2.pak --sc2 "/path/to/Soulcalibur II.cue"
```

Open the pak with `openkumite sc2.pak`, or add it in the launcher. It holds data from your disc: keep it for your own use.

- `docs/`: [how to play](docs/soulcalibur2.md), [command line options](docs/options.md) and how the logic is built
- `game/`: the game's logic (rules, menus, modes, picture)
- `build_logic.sh`: builds the logic as WASM into `logic/` (not in git), which goes into the pak
- `src/`: the pak builder. [ok_soulcalibur2_converter](https://github.com/openkumite/ok_soulcalibur2_converter) reads the disc

`sh check.sh` runs every check.
