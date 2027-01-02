use super::{
    board::{self, tone, Board, Letters, Shout, Shown, Style, MIDDLE, SMALL, TITLE},
    data, menu, pause,
    performance::{Cut, Shot, NUMBER},
    records::List,
    voices::{called, called_four, Call},
    Mode, Play, Screen, EXTRA,
};
use crate::rules::{
    data::Level,
    melee::{Melee, Rule},
    Fight, Impact, CALL, LIFE, STAGES,
};
use anyhow::{Context, Result};
use kumite_sdk::ui::{pos2, vec2, Color32 as C, Painter, Rect, Texture, TextureId};
use ok_pak_party::SEATS;
use ok_soulcalibur2_converter::{archive::sections, texture};
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
pub struct Art {
    images: BTreeMap<usize, Texture>,
    battle: Option<Vec<Texture>>,
    /// By record, section and place in its bank.
    pictures: BTreeMap<(usize, usize, usize), Texture>,
    ramp: Option<Texture>,
    blot: Option<Texture>,
    /// Some(None): the pack has none.
    letters: Option<Option<Letters>>,
}
impl Art {
    pub fn write(&mut self, root: &Path) {
        self.letters.get_or_insert_with(|| Letters::read(root));
    }
    pub fn letters(&self) -> Option<&Letters> {
        self.letters.as_ref()?.as_ref()
    }
    pub fn picture(&mut self, root: &Path, record: usize, section: usize, index: usize) -> Result<Shown> {
        let entry = match self.pictures.entry((record, section, index)) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let (size, rgba) = board::decode(root, record, section, index)?;
                e.insert(Texture::new(size, true, &rgba))
            }
        };
        Ok((entry.id(), entry.size()))
    }
    /// White, from clear to whole.
    pub fn ramp(&mut self) -> TextureId {
        self.ramp.get_or_insert_with(|| Texture::new([256, 1], true, &(0..=255).flat_map(|a| [255, 255, 255, a]).collect::<Vec<u8>>())).id()
    }
    /// White that thins out from its middle.
    pub fn blot(&mut self) -> TextureId {
        let texel = |i: usize| {
            let [x, y] = [i % 64, i / 64].map(|v| (v as f32 - 31.5) / 32.);
            [255, 255, 255, (255. * (1. - x.hypot(y)).max(0.).powf(1.5)) as u8]
        };
        self.blot.get_or_insert_with(|| Texture::new([64; 2], true, &(0..64 * 64).flat_map(texel).collect::<Vec<u8>>())).id()
    }
    fn battle(&mut self, root: &Path) -> Result<&[Texture]> {
        if self.battle.is_none() {
            let bytes = data::record(root, 2, 5)?;
            let parts = sections(&bytes);
            let bank = texture::textures(parts.get(3).context("battle interface")?)?;
            let mut images = Vec::new();
            for i in 0..12 {
                let t = bank.iter().find(|t| t.index == i).context("missing battle texture")?;
                images.push(Texture::new([t.w, t.h], true, &t.decode()));
            }
            self.battle = Some(images);
        }
        self.battle.as_deref().context("missing battle art")
    }
    fn image(&mut self, root: &Path, slot: usize) -> Result<TextureId> {
        if let std::collections::btree_map::Entry::Vacant(entry) = self.images.entry(slot) {
            let b = data::record(root, 2, slot)?;
            let data = sections(&b);
            let bank = texture::textures(data.first().context("interface data")?)?;
            let t = bank.first().context("interface texture")?;
            entry.insert(Texture::new([t.w, t.h], true, &t.decode()));
        }
        Ok(self.images[&slot].id())
    }
}
// Printed names in the US battle sheet. Each row is 20 texels tall.
// Entries are indexed by roster slot, independently of the active weapon style.
const NAMES: [(usize, usize, usize); 24] = [
    (2, 0, 101),
    (120, 5, 226),
    (2, 1, 52),
    (66, 1, 115),
    (2, 3, 68),
    (120, 6, 205),
    (120, 0, 155),
    (180, 0, 234),
    (120, 2, 215),
    (120, 3, 230),
    (2, 4, 109),
    (2, 5, 97),
    (2, 7, 108),
    (2, 8, 87),
    (2, 9, 64),
    (2, 10, 108),
    (120, 7, 191),
    (120, 4, 212),
    (2, 11, 89),
    (2, 6, 84),
    (2, 2, 106),
    (120, 1, 206),
    (120, 11, 226),
    (120, 8, 209),
];
/// As the original writes a time.
pub(super) fn time(t: u32) -> String {
    format!("{}'{:02}\"{:02}", t / 3600, t / 60 % 60, t % 60 * 100 / 60)
}
/// What a match is about, in the upper corners.
fn corners(b: &Board, game: &Play, fight: &Fight, whole: bool) {
    let run = &game.series;
    let [beyond, above] = b.beyond();
    let (out, y) = (beyond.min(128.), 6. - above);
    let other = !(game.tick / 60).is_multiple_of(2);
    let right = match run.mode {
        Mode::TimeAttack | Mode::Survival if other => menu::variant(run.mode, game.variant).to_uppercase(),
        mode => menu::title(mode, game.variant),
    };
    b.spaced(SMALL, 0, [499. + out, y], &right);
    let left = match run.mode {
        Mode::TimeAttack | Mode::Arcade => format!("STAGE {}  {}", run.cleared + 1, time(run.elapsed)),
        Mode::Survival => format!("BATTLE {}  {}", run.cleared + 1, time(run.elapsed)),
        Mode::Team => format!("STAGE {}  {} VS {}", run.cleared + 1, run.remaining(0), run.remaining(1)),
        Mode::VersusTeam => format!("{} VS {}", run.remaining(0), run.remaining(1)),
        Mode::WeaponMaster if (game.tick / 60).is_multiple_of(2) => format!("CHAPTER {}", game.campaign.chapter() + 1),
        Mode::WeaponMaster => format!("STAGE {}", crate::rules::master::number(game.campaign.index)),
        _ => format!("BATTLE {}", fight.round),
    };
    if whole {
        b.spaced(SMALL, 0, [140. - out, y], &left);
    }
}
/// A gauge with its fighter's name, `down` from the first ones' place.
struct Gauge {
    right: bool,
    down: f32,
    /// How much of it is there, and how much of that is filled already.
    ratio: f32,
    filled: f32,
    slot: usize,
    /// The rounds won, and to win.
    lamps: (u8, u8),
}
/// A part of the battle's pictures, from the middle of the window's upper edge.
fn part(b: &Board, art: &[Shown], index: usize, src: [f32; 4], [x, y, right, bottom]: [f32; 4], mirror: bool) {
    let (id, size) = art[index];
    let [w, h] = size.map(|v| v as f32);
    let [u, v, u2, v2] = src;
    let (l, r) = if mirror { (u2 - 0.5, u + 0.5) } else { (u + 0.5, u2 - 0.5) };
    let uv = Rect::from_min_max(pos2(l / w, (v + 0.5) / h), pos2(r / w, (v2 - 0.5) / h));
    let [_, above] = b.beyond();
    b.p.image(id, b.rect([320. + x, y - above, 320. + right, bottom - above]), uv, C::WHITE);
}
fn gauge(b: &Board, art: &[Shown], g: &Gauge) {
    // (the frames keep to the window's edges)
    let outside = 320. + b.beyond()[0].min(128.) - 11.;
    let right = g.right;
    let side = |a: f32, b: f32, top: f32, bottom: f32| if right { [a, top + g.down, b, bottom + g.down] } else { [-b, top + g.down, -a, bottom + g.down] };
    // Stretch only the straight run between the two silver fittings.
    part(b, art, 0, [0., 0., 100., 42.], side(outside - 100., outside, 27., 69.), right);
    part(b, art, 0, [100., 0., 220., 42.], side(98., outside - 100., 27., 69.), right);
    part(b, art, 0, [220., 0., 264., 42.], side(54., 98., 27., 69.), right);
    if g.ratio > 0. {
        part(b, art, if g.ratio <= 0.25 { 3 } else { 2 }, [1., 0., 14., 16.], side(57., 57. + (outside - 68.) * g.ratio * g.filled, 30., 47.), right);
    }
    let (from, row, to) = NAMES[g.slot];
    let y = (20 * row) as f32;
    part(b, art, 11, [from as f32, y, to as f32, y + 20.], side(outside - 15. - (to - from) as f32, outside - 15., 51., 71.), false);
    let (won, all) = g.lamps;
    for j in 0..all {
        let x = 56. + 22. * j as f32;
        part(b, art, 4, [0., 0., 27., 20.], side(x - 13., x + 14., 49., 69.), right);
        if j < won {
            part(b, art, 5, [0., 0., 16., 16.], side(x - 8., x + 8., 52., 68.), right);
        }
    }
}
/// The seconds left; None: no limit.
fn clock(b: &Board, art: &[Shown], left: Option<usize>) {
    part(b, art, 1, [0., 0., 136., 62.], [-68., 9., 68., 71.], false);
    let late = left.is_some_and(|l| l < 10);
    let style = Style { face: TITLE, scale: [0.649; 2], ink: if late { board::RED } else { board::WHITE }, color: C::WHITE, add: !late };
    b.write(0, [320., 22.6 - b.beyond()[1]], style, &left.map_or("\u{4}".into(), |l| l.to_string()));
}
fn filled(opening: usize) -> f32 {
    ((CALL - opening.min(CALL)) as f32 / 45.).min(1.)
}
fn battle(b: &Board, fight: &Fight, art: &[Shown]) {
    for (id, actor) in fight.actors.iter().enumerate() {
        let ratio = (actor.life as f32 / fight.mission.as_ref().map_or(fight.life, |m| m.max_life[id]) as f32).clamp(0., 1.);
        // (a mission has the fighters' portraits there)
        let lamps = if fight.mission.is_some() { (0, 0) } else { (fight.wins[id], fight.target_wins) };
        gauge(b, art, &Gauge { right: id == 1, down: 0., ratio, filled: filled(fight.opening), slot: actor.slot, lamps });
    }
    let left = fight.time_limit().saturating_sub(fight.time).div_ceil(60);
    clock(b, art, (!fight.training && fight.time_limit() != usize::MAX).then_some(left));
}
/// The seats' colours in a fight of more than two, or online.
pub(super) const SEAT_COLOURS: [C; SEATS] = [C::from_rgb(255, 112, 84), C::from_rgb(255, 196, 64), C::from_rgb(96, 172, 255), C::from_rgb(110, 232, 150)];
/// Two gauges on each side, and over each head whose it is.
fn four(b: &Board, m: &Melee, art: &[Shown], names: &[String; SEATS], heads: &[Option<glam::Vec2>; SEATS], aims: [bool; SEATS]) {
    let [beyond, above] = b.beyond();
    for (i, actor) in m.actors.iter().enumerate() {
        let (right, down) = (i >= 2, if i % 2 == 0 { 0. } else { 45. });
        // (a team's rounds are by its first)
        let lamps = if m.rule == Rule::Teams && i % 2 == 1 { (0, 0) } else { (m.wins[m.rule.team(i)], Melee::WINS) };
        let ratio = (actor.life as f32 / LIFE as f32).clamp(0., 1.);
        gauge(b, art, &Gauge { right, down, ratio, filled: filled(m.opening), slot: actor.slot, lamps });
        let (x, across) = (107. + beyond.min(128.) * 0.3, if right { -1 } else { 1 });
        let colour = if m.alive(i) { SEAT_COLOURS[i] } else { C::from_gray(110) };
        b.text(SMALL, across, [320. + if right { x } else { -x }, 52. + down - above], 0.8, colour, &names[i]);
        if let Some(head) = heads[i] {
            let screen = b.p.screen;
            let [x, y] = b.at(screen.min + vec2(head.x * screen.width(), head.y * screen.height()));
            b.text(SMALL, 0, [x + 1., y - 15.], 0.8, C::BLACK, &names[i]);
            b.text(SMALL, 0, [x, y - 16.], 0.8, colour, &names[i]);
            // (whom a player here has chosen, in that player's colour)
            for (n, seat) in (0..SEATS).filter(|&k| aims[k] && m.alive(k) && m.locks[k] == Some(i)).enumerate() {
                let y = y - 28. - 11. * n as f32;
                b.text(SMALL, 0, [x + 1., y + 1.], 0.7, C::BLACK, "TARGET");
                b.text(SMALL, 0, [x, y], 0.7, SEAT_COLOURS[seat], "TARGET");
            }
        }
    }
    clock(b, art, Some(crate::rules::LIMIT.saturating_sub(m.time).div_ceil(60)));
    if m.opening > 0 {
        called_out(b, m.opening, &called_four(m));
    }
    if let Some((_, words)) = m.verdict() {
        b.shout(words, RESULT, m.finished as f32 - 12., 0.);
    }
}
/// What `party.rs` shows of a match.
pub(super) enum Match<'a> {
    Two(&'a Fight),
    Four(&'a Melee, &'a [String; SEATS], &'a [Option<glam::Vec2>; SEATS], [bool; SEATS]),
}
pub(super) fn matched(p: &Painter, art: &mut Art, root: &Path, shown: &Match<'_>) -> Result<()> {
    let gauges: Vec<Shown> = art.battle(root)?.iter().map(|t| (t.id(), t.size())).collect();
    let b = Board::new(p, art, root);
    match shown {
        Match::Two(fight) => {
            battle(&b, fight, &gauges);
            calls(&b, fight);
        }
        Match::Four(m, names, heads, aims) => four(&b, m, &gauges, names, heads, *aims),
    }
    Ok(())
}
const FIGHT: Shout = Shout { y: 226., ink: board::SLATE, grow: 3e-4, stretch: 0., drift: 12. };
const BATTLE: Shout = Shout { y: 150., ink: board::SLATE, grow: 2e-4, stretch: 0., drift: -3. };
const RESULT: Shout = Shout { y: 308., ink: board::GOLDEN, grow: 1.2e-4, stretch: 3., drift: 0. };
fn called_out(b: &Board, opening: usize, call: &Call) {
    let age = (CALL - opening) as f32;
    let text = match call {
        Call::Battle(None) => "BA$l8TTLE".into(),
        Call::Battle(Some(n)) => format!("BA$l8TTLE {n}"),
        Call::Last => "FINAL BA$l8TTLE".into(),
    };
    b.shout(&text, BATTLE, age, age - (CALL - 12) as f32);
    b.shout("FI$l2GHT!!", FIGHT, age - 60., age - (CALL - 12) as f32);
}
/// The call of a round and its result.
fn calls(b: &Board, fight: &Fight) {
    if fight.opening > 0 {
        called_out(b, fight.opening, &called(fight));
    }
    let Some(winner) = fight.result else { return };
    let out = fight.ring_out;
    let text = if winner == 2 {
        if fight.actors.iter().all(|a| a.life == 0) {
            "DOUBLE K.O.!!"
        } else if out == [true; 2] {
            "RING OUT!!"
        } else {
            "TIME'S UP!!"
        }
    } else if out[1 - winner] {
        "RING OUT!!"
    } else if fight.time >= fight.time_limit() {
        "TIME'S UP!!"
    } else if fight.actors[winner].life == fight.life {
        "PERFECT!!"
    } else {
        "K.O.!!"
    };
    b.shout(text, RESULT, fight.finished as f32 - 12., 0.);
}
pub(super) fn blinks(tick: usize) -> bool {
    tick % 60 < 40
}
/// The scenes around a match.
fn scene(game: &Play, b: &Board, fight: &Fight, cut: Cut) {
    let [_, above] = b.beyond();
    let age = cut.tick as f32;
    corners(b, game, fight, false);
    let line = super::voices::Bank::subtitle(&game.voices, cut, fight).filter(|_| game.settings.subtitle);
    if let Some(line) = line {
        let band = board::flat(0x19, 0x19, 0x33, 0x46);
        b.dim([0., 355., 80., 380.], band);
        b.fill([80., 355., 560., 380.], band);
        b.dim([640., 355., 560., 380.], band);
        b.text(SMALL, 0, [320., 357.], 1., tone(0x80, 0x80, 0x93, 0x80), line);
    }
    if game.mode == Mode::WeaponMaster && matches!(cut.shot, Shot::Arena | Shot::Entrance(_)) {
        super::atlas::entrance(b, game, cut.shot);
    }
    if let (Shot::Entrance(side), EXTRA..) = (cut.shot, game.variant) {
        // The weapon has a name in the Extra modes.
        let (across, x, edge) = [(-1, 24., [300., -b.beyond()[0]]), (1, 616., [340., 640. + b.beyond()[0]])][side];
        b.dim([edge[0], 319., edge[1], 340.], C::BLACK);
        let name = game.campaign.book.weapons[game.picks[side]].get(game.arms[side]).map_or("", String::as_str);
        b.text(SMALL, across, [x, 320.], 1., C::WHITE, name);
    }
    let timed = matches!(cut.shot, Shot::Victory(0)) && game.mode == Mode::TimeAttack && fight.match_over();
    let y = if line.is_some() || timed { 300. } else { 340. };
    match cut.shot {
        Shot::Arena => {
            let title = format!("\u{5}{}", super::soundtrack::title(STAGES[game.stage]));
            b.text(SMALL, 1, [620. + b.beyond()[0], 380.], 1., tone(0, 0x80, 0, 0x80), &title);
        }
        Shot::Entrance(_) => {}
        Shot::Victory(i) => {
            let won = i == 0;
            let (text, ink, grow) = if !game.mode.single() {
                let slot = game.picks[i];
                (format!("{} WINS!!", b.written(slot, &game.names[slot])), board::GOLDEN, 1.15e-4)
            } else if won {
                ("Y$l7O$l3U WIN!!".into(), board::GOLDEN, 1.5e-4)
            } else {
                ("Y$l7O$l3U LOS$l2E!!".into(), board::ROSE, 1e-4)
            };
            b.shout(&text, Shout { y, ink, grow, stretch: 0., drift: 0. }, age - 24., 0.);
            if let Some(&record) = game.series.rival.get(game.series.splits.len().wrapping_sub(1)).filter(|_| timed) {
                super::result::against(b, 198., "PLAYER TIME", game.series.elapsed, record);
            }
            if cut.holding(fight) && game.mode.versus() {
                let x = if won { 368. } else { 20. };
                let left = 9_usize.saturating_sub(game.waited / NUMBER);
                b.spaced(SMALL, -1, [x, 60. - above], &format!("VERSUS CONTINUE? {left}"));
            }
        }
        Shot::Continue(_) => {
            let gold = Style { face: TITLE, scale: [1.; 2], ink: board::GOLDEN, color: C::WHITE, add: false };
            b.write(0, [320., 278.], gold, "CONTINUE?");
            b.write(0, [320., 338.], gold, &(9 - (cut.tick / NUMBER).min(9)).to_string());
            if blinks(cut.tick) {
                b.spaced(SMALL, 0, [320., 390.], "PRESS START");
            }
        }
        Shot::Naming | Shot::End | Shot::Ranking(_) | Shot::Result => {}
        Shot::Over(_) | Shot::Parting(_) => {
            let age = if let Shot::Parting(since) = cut.shot { age - since as f32 } else { age };
            b.shout("GAME OVER", Shout { y: 340., ink: board::ORANGE, grow: 1e-4, stretch: 0., drift: 0. }, age, 0.);
        }
    }
    let skip = match cut.shot {
        Shot::Arena | Shot::Entrance(_) => true,
        Shot::Victory(_) => !fight.match_over(),
        _ => false,
    };
    if skip && blinks(cut.tick) {
        b.spaced(SMALL, 0, [320., 410.], "PRESS START TO SKIP");
    }
}
/// How high the hits of Practice came and what they took.
fn hits(b: &mut Board, fight: &Fight, marks: [Option<glam::Vec2>; 2]) {
    let screen = b.p.screen;
    for (hit, point) in fight.impacts.iter().zip(marks) {
        let (Some(hit), Some(point)) = (hit, point) else { continue };
        if hit.guarded {
            continue;
        }
        let [x, y] = b.at(screen.min + vec2(point.x * screen.width(), point.y * screen.height()));
        let alpha = ((Impact::TICKS - hit.age) as f32 / 7.).min(1.);
        let word = match hit.level {
            Level::High => Some(("HIGH", C::from_rgb(131, 38, 224))),
            Level::Mid => Some(("MID", C::from_rgb(255, 204, 8))),
            Level::Low => Some(("LOW", C::from_rgb(36, 148, 243))),
            Level::Unknown => None,
        };
        if let Some((msg, color)) = word {
            for (w, h, color) in [(56., 32., color), (56., 32., color), (24., 15., C::from_rgb(120, 130, 160))] {
                b.blot([x - w, y - h, x + w, y + h], color.gamma_multiply(alpha));
            }
            b.slanted([x, y - 9.], 0.42, C::WHITE.gamma_multiply(alpha), msg);
        }
        let sign = if hit.toward_attacker.dot(fight.actors[0].position - fight.actors[1].position) > 0. { 1. } else { -1. };
        let x = x + sign * (64. + 2. * hit.age as f32);
        let y = y - 4.;
        let color = if hit.age < 16 { C::WHITE } else { C::YELLOW };
        b.text(MIDDLE, 0, [x.clamp(18., 622.), y - 12.], 1., color.gamma_multiply(alpha), &hit.damage.to_string());
    }
}

/// The record of the picture behind the last GAME OVER.
const SOUL_EDGE: usize = 20;
pub fn paint(game: &mut Play, p: &Painter) -> Result<()> {
    let naming = game.naming();
    if let Some(player) = &mut game.cinema {
        player.paint(p, &mut game.art, &game.root)?;
        if let Some(entry) = game.entry.as_ref().filter(|_| naming) {
            entry.paint(&Board::new(p, &mut game.art, &game.root));
        }
        return Ok(());
    }
    if game.notices.is_some() {
        return super::unlocks::paint(game, p);
    }
    match game.screen {
        Screen::Master => return super::atlas::paint(game, p),
        Screen::Mode => return menu::mode(game, p),
        Screen::Settings => return menu::settings(game, p),
        Screen::Records => return super::records::paint(game, p),
        Screen::Arena => return menu::arenas(game, p),
        Screen::Meeting if game.tick >= game.entered => return menu::versus(game, p),
        Screen::Roster | Screen::Meeting => return menu::select(game, p),
        _ => {}
    }
    let touch = crate::touch();
    let mut screen = p.screen;
    if touch && game.fight.is_some() && game.cut.is_none() {
        screen.min.y += 28_f32.min(screen.height() * 0.08);
    }
    let mut art = std::mem::take(&mut game.art);
    let shown = (|| {
        let Some(fight) = &game.fight else { return Ok(false) };
        let gauges: Vec<Shown> = art.battle(&game.root)?.iter().map(|t| (t.id(), t.size())).collect();
        let mut b = Board::within(p, &mut art, &game.root, screen);
        if game.replay.current().is_some() {
            let [beyond, above] = b.beyond();
            b.fill([-beyond - 1., -above - 1., 641. + beyond, 28.], C::BLACK);
            b.fill([-beyond - 1., 419., 641. + beyond, 449. + above], C::BLACK);
            corners(&b, game, fight, false);
            b.spaced(MIDDLE, 0, [480., 80.], "REPLAY");
            if blinks(game.tick) {
                b.spaced(SMALL, 0, [320., 421.], "PRESS START TO SKIP");
            }
        } else if let Some(cut) = game.cut {
            if let (Shot::Ranking(_), Some(list)) = (cut.shot, List::of(game.mode, game.variant)) {
                super::records::ranking(game, &mut b, list, cut.tick)?;
            } else if let (Shot::Result, Some(list)) = (cut.shot, List::of(game.mode, game.variant)) {
                corners(&b, game, fight, false);
                super::result::paint(&mut b, game, list, cut.tick)?;
            } else if let (Shot::Naming, Some(entry)) = (cut.shot, &game.entry) {
                entry.paint(&b);
            } else if cut.shot == Shot::End {
                p.rect_filled(p.screen, 0., C::BLACK);
                b.image(SOUL_EDGE, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
                b.write(0, [320., 317.], Style { face: TITLE, scale: [1.; 2], ink: board::ORANGE, color: C::WHITE, add: false }, "GAME OVER");
            } else {
                scene(game, &b, fight, cut);
            }
            let edge = if matches!(cut.shot, Shot::Arena | Shot::Entrance(_)) {
                cut.tick.min(cut.duration(fight).saturating_sub(cut.tick + 1))
            } else if cut.shot == Shot::Naming {
                12
            } else {
                cut.tick
            };
            p.rect_filled(p.screen, 0., C::from_black_alpha(150 - (edge * 150 / 12).min(150) as u8));
        } else {
            let training = &game.training;
            let practice = |b: &Board| b.spaced(SMALL, 0, [499. + b.beyond()[0].clamp(0., 128.), 6.], &menu::title(Mode::Practice, game.variant));
            if let Some(show) = &training.show {
                practice(&b);
                pause::shown(&mut b, &fight.actors[0].style.guide, show.at, show.data);
            } else if fight.training && training.setup.info == 2 {
                if game.pause.is_none() {
                    pause::practice(&mut b, &training.setup, (fight.last_damage, fight.last_percent), training.combo, training.last);
                }
            } else {
                battle(&b, fight, &gauges);
                if !game.paused() && !fight.training {
                    corners(&b, game, fight, true);
                }
                if game.pause.is_none() && fight.training {
                    practice(&b);
                }
                if game.pause.is_none() && !fight.training {
                    super::atlas::struggle(&mut b, game, fight)?;
                    calls(&b, fight);
                }
                if game.versus.is_some() && fight.match_over() && fight.finished > 55 && blinks(game.tick) {
                    b.spaced(SMALL, 0, [320., 410.], "PRESS START");
                }
            }
            if fight.training && training.setup.info > 0 && game.pause.is_none() {
                hits(&mut b, fight, game.scene.as_ref().map(|scene| scene.effects.marks).unwrap_or_default());
            }
        }
        if let Some(pause) = &game.pause {
            pause::paint(&mut b, game, fight, pause);
        }
        anyhow::Ok(true)
    })();
    game.art = art;
    if !shown? {
        p.rect_filled(screen, 0., C::BLACK);
        if game.screen == Screen::Title {
            let image = game.art.image(&game.root, 12)?;
            let b = Board::new(p, &mut game.art, &game.root);
            p.image(image, b.rect([0., 0., 640., 448.]), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), C::WHITE);
            b.namco(392.);
            if blinks(game.tick) {
                b.spaced(SMALL, 0, [320., 280.], "PRESS START");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_is_written_as_the_original_does() {
        assert_eq!([0, 3599, 3601].map(super::time), ["0'00\"00", "0'59\"98", "1'00\"01"]);
    }
}
