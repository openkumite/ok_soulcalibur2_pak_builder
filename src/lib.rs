//! Soulcalibur II's pak builder: the game's logic (`game/`, built into `logic/soulcalibur2.wasm`) and the player's own disc, as
//! `ok_soulcalibur2_converter` reads it, become one pak.

use anyhow::{ensure, Result};
use ok_converter_common::disc::Iso;
use ok_pak_common::builder::{Game, Input, InputKind, Job, OldSave, Out, Pak, PakBuilder, Saves, Sources, Vfs};
use ok_soulcalibur2_converter::pack::Pack;

const LOGIC: &[u8] = include_bytes!("../logic/soulcalibur2.wasm");

pub const GAME: Game = Game {
    id: "sc2",
    name: "Soulcalibur II",
    // (the builder's: OpenKumite offers a pak its new logic only when they differ)
    version: env!("CARGO_PKG_VERSION"),
    data: 0,
    stage: Some("PROTOTYPE"),
    inputs: &[Input {
        id: "sc2",
        name: "Soulcalibur II",
        about: "PlayStation 2, USA (SLUS-20643). Native prototype. Choose an ISO or a 7z archive of your disc.",
        choose: "Choose its disc image: the .cue (its .bin file beside it), .iso, .chd, or a .zip of it.",
        required: true,
        kind: InputKind::Image,
        types: &[],
        bytes: 1_200_000_000,
        optional: &[],
    }],
};

pub struct Soulcalibur2;

impl PakBuilder for Soulcalibur2 {
    fn games(&self) -> &'static [Game] {
        &[GAME]
    }
    fn logic(&self) -> &'static [u8] {
        LOGIC
    }
    fn build(&self, game: &str, from: &Sources, job: &Job, out: &mut dyn Out) -> Result<()> {
        ensure!(game == GAME.id, "no game {game}");
        let mut iso = Iso::open(job.disc(from, GAME.id)?.data()?)?;
        let pack = Pack::open(&mut iso)?;
        let pak = Pak::new(&GAME, LOGIC, job, out)?;
        pack.extract(&mut iso, |_, name, bytes| pak.write(name, bytes), job.log)?;
        pak.finish()
    }
    fn old_saves(&self, _: &str, _: &dyn Saves) -> Vec<OldSave> {
        vec![OldSave::json("records", "openkumite_save_sc2.json"), OldSave::new("weapon_master", "openkumite_weapon_master.json")]
    }
}
