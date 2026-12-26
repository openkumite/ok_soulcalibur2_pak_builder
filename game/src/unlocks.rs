//! What playing opens, and the notices of it (`0x1a23b8`, `0x1a30b0`, `docs/soulcalibur2.md`). Nothing is locked, or told,
//! while Unlock All Characters is on.
use super::{
    board::{self, tone, Board, Style, SMALL, TITLE},
    records::List,
    rules::{
        master::{strings, Progress},
        route::{Extra, Held},
    },
    Mode, Play, EXTRA,
};
use anyhow::{Context, Result};
use kumite_sdk::ui::{pos2, Color32 as C, Painter, Rect, Texture};
use ok_soulcalibur2_converter::{archive::sections, pack::TABLES, FIGHTER_IDS};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Fighter(usize),
    Mode(Mode, usize),
    /// The place in the list of the arenas that have to be opened.
    Arena(usize),
}
/// By its number in the program's list, which is its picture's, too: the mission that opens it, counted from 0, and the runs
/// of a mode that do: so many, or so many won (in Survival: so many wins in one).
type Prize = (u8, What, Option<usize>, Option<(List, u32, u32)>);
const PRIZES: [Prize; 24] = [
    (0, What::Fighter(5), None, None),
    (1, What::Fighter(1), None, None),
    (2, What::Fighter(9), None, None),
    (3, What::Fighter(18), None, None),
    (4, What::Fighter(12), None, None),
    (5, What::Fighter(20), None, None),
    (6, What::Fighter(21), None, None),
    (7, What::Fighter(22), None, None),
    (62, What::Mode(Mode::Arcade, EXTRA), None, Some((List::Arcade, 10, 1))),
    (63, What::Mode(Mode::Versus, EXTRA), None, Some((List::ExtraArcade, 5, 1))),
    (64, What::Mode(Mode::TimeAttack, EXTRA), Some(15), Some((List::Standard, 5, 1))),
    (65, What::Mode(Mode::TimeAttack, EXTRA + 1), Some(35), Some((List::ExtraStandard, 5, 1))),
    (66, What::Mode(Mode::TimeAttack, EXTRA + 2), Some(52), Some((List::ExtraAlternative, 5, 1))),
    (67, What::Mode(Mode::Survival, EXTRA), Some(21), Some((List::Survival, 5, 50))),
    (68, What::Mode(Mode::Survival, EXTRA + 1), Some(49), Some((List::ExtraSurvival, 5, 20))),
    (69, What::Mode(Mode::Survival, EXTRA + 2), Some(56), Some((List::DeathMatch, 5, 20))),
    (70, What::Mode(Mode::Team, EXTRA), Some(39), Some((List::Team, 5, 1))),
    (71, What::Mode(Mode::VersusTeam, EXTRA), None, Some((List::ExtraTeam, 5, 1))),
    (72, What::Mode(Mode::Practice, EXTRA), Some(0), None),
    (83, What::Arena(0), Some(24), None),
    (84, What::Arena(1), Some(2), None),
    (85, What::Arena(2), Some(10), None),
    (86, What::Arena(3), Some(30), None),
    (87, What::Arena(4), Some(22), None),
];
/// The program's list of what can be opened: 8 bytes each, the name's number at 4.
const NAMES: usize = 0x3f_e3c8;
/// The record of the first one's picture, and the one behind them all.
const PICTURES: usize = 297;
const BEHIND: usize = 19;
/// The ticks a notice stays at least.
const STAY: usize = 20;
/// How far a picture starts from its place, and how much nearer it comes each tick.
const AWAY: f32 = 470.;
const NEARER: f32 = 0.6;

/// The notices to be shown, the first one's picture and words, and when it came.
pub(super) struct Notices {
    left: Vec<(u8, String)>,
    since: usize,
    /// What lies behind the words.
    band: Option<Texture>,
}
/// A picture under the original's flat violet, which it takes away from what it covers.
fn shaded(root: &Path, record: usize) -> Result<Texture> {
    let (size, mut rgba) = board::decode(root, record, 0, 0)?;
    for [r, g, b, _] in rgba.as_chunks_mut::<4>().0 {
        [*r, *g, *b] = [r.saturating_sub(159), g.saturating_sub(120), b.saturating_sub(159)];
    }
    Ok(Texture::new(size, true, &rgba))
}
impl Play {
    /// Whether one of these was won.
    fn won(&self, (_, what, mission, runs): Prize) -> bool {
        let done: &Progress = &self.campaign.profile;
        if let What::Fighter(slot) = what {
            return done.unlocked(slot);
        }
        let enough = |(list, all, wins)| {
            // (each of the original's courses counts)
            let lists: &[List] = if list == List::Standard { &[List::Standard, List::Alternative, List::Extreme] } else { &[list] };
            let [ran, won] = lists.iter().map(|&l| self.records.runs(l)).fold([0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
            // (the later courses wait for Sophitia and Seung Mina)
            (ran >= all || won >= wins) && (!matches!(list, List::ExtraStandard | List::ExtraAlternative) || done.unlocked(5) && done.unlocked(1))
        };
        mission.is_some_and(|id| done.done(id)) || runs.is_some_and(enough)
    }
    fn holds(&self, what: What) -> bool {
        self.unlock_all || PRIZES.iter().any(|p| p.1 == what && self.won(*p))
    }
    pub(super) fn shows(&self) -> super::menu::Shows {
        let modes = PRIZES.iter().filter_map(|p| if let What::Mode(mode, variant) = p.1 { Some((mode, variant)) } else { None });
        super::menu::Shows { started: self.campaign.profile.started(), extras: modes.filter(|&(mode, variant)| self.opened(mode, variant)).collect() }
    }
    /// Whether a mode's variant can be played.
    pub(super) fn opened(&self, mode: Mode, variant: usize) -> bool {
        variant < EXTRA || self.extra.is_some() && self.holds(What::Mode(mode, variant))
    }
    pub(super) fn arena_open(&self, i: usize) -> bool {
        self.holds(What::Arena(i))
    }
    /// The weapons a fighter can choose from in the Extra modes.
    pub(super) fn held(&self, fighter: usize) -> Vec<usize> {
        self.campaign.arms(fighter).into_iter().filter(|&item| self.unlock_all || self.campaign.profile.owned(fighter, item)).collect()
    }
    /// The tables of the Extra modes with what the player holds, where the variant is one of theirs.
    pub(super) fn holdings(&self) -> Option<(std::sync::Arc<Extra>, Held)> {
        let extra = self.extra.clone().filter(|_| self.variant >= EXTRA)?;
        let mut arms = vec![0; 33];
        for (slot, &id) in FIGHTER_IDS.iter().enumerate() {
            arms[usize::from(id)] = self.held(slot).into_iter().fold(0, |all, item| all | 1 << item);
        }
        Some((extra, Held { arms, arenas: std::array::from_fn(|i| self.arena_open(i)) }))
    }
    /// What was won since the last time is told, once.
    pub(super) fn announce(&mut self) {
        if self.unlock_all {
            return;
        }
        let new: Vec<u8> = PRIZES.iter().filter(|p| self.won(**p) && !self.records.told.contains(&p.0) && (self.extra.is_some() || matches!(p.1, What::Fighter(_)))).map(|p| p.0).collect();
        if new.is_empty() {
            return;
        }
        match self.notices(&new) {
            Ok(left) => self.notices = Some(Notices { left, since: self.tick, band: None }),
            Err(e) => kumite_sdk::log(&format!("notices: {e:#}")),
        }
        self.records.told.extend(new);
        super::keep("records", &self.records);
    }
    fn notices(&self, new: &[u8]) -> Result<Vec<(u8, String)>> {
        let tables = kumite_fs::read(&self.root.join("tables.bin"))?;
        let text = super::data::record(&self.root, 2, 26)?;
        let lines = strings(sections(&text).get(4).context("missing texts")?, 226)?;
        let row = |id: u8| tables.get(NAMES - TABLES.start + 8 * usize::from(id)..)?.first_chunk::<8>();
        new.iter()
            .map(|&id| {
                let row = row(id).context("short tables")?;
                // "... is now selectable.", "... has been added.", "... Mode has been added."
                let sentence = match row[0] {
                    1 => 58,
                    5 => 65,
                    _ => 63,
                };
                let name = usize::from(u16::from_le_bytes([row[4], row[5]])).checked_sub(1).and_then(|i| lines.get(i)).context("missing name")?;
                Ok((id, lines[sentence].replace("%s", name)))
            })
            .collect()
    }
    /// True: a notice was there, and took the key.
    pub(super) fn read_notice(&mut self, confirms: bool) -> bool {
        let Some(notices) = &mut self.notices else { return false };
        if confirms && self.tick > notices.since + STAY {
            notices.left.remove(0);
            notices.since = self.tick;
            if notices.left.is_empty() {
                self.notices = None;
            }
        }
        true
    }
}
pub(super) fn paint(game: &mut Play, p: &Painter) -> Result<()> {
    let Some(notices) = &mut game.notices else { return Ok(()) };
    let Some((id, text)) = notices.left.first() else { return Ok(()) };
    if notices.band.is_none() {
        notices.band = Some(shaded(&game.root, BEHIND)?);
    }
    let band = notices.band.as_ref().map(Texture::id).context("no band")?;
    let age = game.tick.saturating_sub(notices.since);
    let mut b = Board::new(p, &mut game.art, &game.root);
    p.rect_filled(p.screen, 0., C::BLACK);
    b.image(BEHIND, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    p.image(band, b.rect([0., 32., 641., 372.]), Rect::from_min_max(pos2(0., 32. / 448.), pos2(1., 372. / 448.)), C::WHITE);
    let x = AWAY * NEARER.powi(age as i32);
    b.image(PICTURES + usize::from(*id), 0, [160. - x, 100., 481. - x, 325.], [0., 0., 320., 224.], C::WHITE)?;
    b.write(-1, [34., 41.], Style { face: TITLE, scale: [1.; 2], ink: board::GOLDEN, color: C::WHITE, add: false }, "CO$l4N$l4GR$l1A$l10T$l2$d1U$u1$l1L$l3A$l10T$l1I$l2O$l4N$l1S$l2!");
    let color = if game.tick % 60 < 40 { C::WHITE } else { tone(0, 0x80, 0x80, 0x80) };
    b.text(SMALL, 0, [320., 338.], 1., color, text);
    if super::hud::blinks(game.tick) {
        b.spaced(SMALL, 0, [320., 398.], "PRESS START");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_extra_mode_and_arena_can_be_won() {
        for (mode, count) in [(Mode::Arcade, 1), (Mode::Versus, 1), (Mode::TimeAttack, 3), (Mode::Survival, 3), (Mode::Team, 1), (Mode::VersusTeam, 1), (Mode::Practice, 1)] {
            assert_eq!(PRIZES.iter().filter(|p| matches!(p.1, What::Mode(m, v) if m == mode && v >= EXTRA)).count(), count);
        }
        assert!((0..5).all(|i| PRIZES.iter().any(|p| p.1 == What::Arena(i) && p.2.is_some())));
    }
}
