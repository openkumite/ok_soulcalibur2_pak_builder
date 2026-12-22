//! Soulcalibur II's pak builder: the game's logic (`game/`, built into `logic/soulcalibur2.wasm`) and the player's own disc, as
//! `ok_soulcalibur2_converter` reads it, become one pak.

use anyhow::{ensure, Result};
use ok_converter_common::disc::Iso;
use ok_pak_common::builder::{Game, Input, Job, Kind, Out, Pak, PakBuilder, Sources, Vfs};
use ok_soulcalibur2_converter::pack::Pack;

const LOGIC: &[u8] = include_bytes!("../logic/soulcalibur2.wasm");
const MANIFEST: &str = include_str!("../logic/manifest.json");

const GAME: Game = Game {
    id: "sc2",
    name: "Soulcalibur II",
    stage: Some("PROTOTYPE"),
    inputs: &[Input {
        id: "sc2",
        name: "Soulcalibur II",
        about: "PlayStation 2, USA (SLUS-20643). Native prototype. Choose an ISO or a 7z archive of your disc.",
        choose: "Choose its disc image: the .cue (its .bin file beside it), .iso, .chd, or a .zip of it.",
        required: true,
        kind: Kind::Image,
        optional: &[],
    }],
};

pub struct Soulcalibur2;

impl PakBuilder for Soulcalibur2 {
    fn games(&self) -> &'static [Game] {
        &[GAME]
    }
    fn build(&self, game: &str, from: &Sources, job: &Job, out: &mut dyn Out) -> Result<()> {
        ensure!(game == GAME.id, "no game {game}");
        let mut iso = Iso::open(job.disc(from, GAME.id)?.data()?)?;
        let pack = Pack::open(&mut iso)?;
        let pak = Pak::new(MANIFEST, LOGIC, job, out)?;
        pack.extract(&mut iso, |_, name, bytes| pak.write(name, bytes), job.log)?;
        pak.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logic_and_its_manifest_make_a_pak_of_the_game() {
        let file = std::env::temp_dir().join(format!("ok_soulcalibur2_{}.pak", std::process::id()));
        let manifest: kumite_pak::Manifest = serde_json::from_str(MANIFEST).unwrap();
        let pak = kumite_pak::Writer::new(std::fs::File::create(&file).unwrap(), &manifest, LOGIC).unwrap();
        pak.finish().unwrap();
        let made = kumite_pak::Pak::open(std::fs::File::open(&file).unwrap()).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!((made.manifest().id.as_str(), made.manifest().name.as_str()), (GAME.id, GAME.name));
    }
}
