use super::{
    board::{self, tone, Board, Letters, Shout, Shown, Style, MIDDLE, SMALL, TITLE},
    data, menu,
    performance::{Cut, Shot, NUMBER},
    voices::{called, Call},
    Mode, Play, Screen, Series,
};
use crate::rules::{data::Level, Fight, Impact, CALL, LIFE, STAGES};
use anyhow::{Context, Result};
use kumite_sdk::ui::{pos2, vec2, Align2, Color32 as C, FontId, Painter, Pos2, Rect, Texture, TextureId};
use ok_soulcalibur2_converter::{archive::sections, texture};
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
pub struct Art {
    images: BTreeMap<usize, Texture>,
    battle: Option<Vec<Texture>>,
    /// By record, section and place in its bank.
    pictures: BTreeMap<(usize, usize, usize), Texture>,
    ramp: Option<Texture>,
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
const GOLD: C = C::from_rgb(255, 216, 134);
const EDGE: C = C::from_rgb(167, 117, 56);
const INK: C = C::from_rgb(13, 17, 31);
const TEAM: [C; 2] = [C::from_rgb(125, 209, 255), C::from_rgb(255, 124, 95)];
fn text(p: &Painter, center: Pos2, size: f32, msg: &str, color: C) {
    let font = FontId::proportional(size);
    p.text(center + vec2(1.5, 1.5), Align2::CENTER_CENTER, msg, font, C::from_black_alpha(color.a()));
    p.text(center, Align2::CENTER_CENTER, msg, font, color);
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
fn corners(b: &Board, fight: &Fight, run: &Series, whole: bool) {
    let [beyond, above] = b.beyond();
    let (out, y) = (beyond.min(128.), 6. - above);
    b.spaced(SMALL, -1, [422. + out, y], if run.mode == Mode::Versus { "VS BATTLE" } else { run.mode.label() });
    let left = match run.mode {
        Mode::TimeAttack | Mode::Arcade => format!("STAGE {}  {}", run.cleared + 1, time(run.elapsed)),
        Mode::Survival => format!("{} WINS", run.cleared + u32::from(fight.result == Some(0))),
        Mode::Team => format!("STAGE {}  {} VS {}", run.cleared + 1, run.remaining(0), run.remaining(1)),
        Mode::VersusTeam => format!("{} VS {}", run.remaining(0), run.remaining(1)),
        _ => format!("BATTLE {}", fight.round),
    };
    if whole {
        b.spaced(SMALL, -1, [27. - out, y], &left);
    }
}
fn battle(b: &mut Board, fight: &Fight, art: &[Shown], run: &Series) {
    let [beyond, above] = b.beyond();
    // (the frames keep to the window's edges)
    let half = 320. + beyond.min(128.);
    let image = |index: usize, src: [f32; 4], [x, y, right, bottom]: [f32; 4], mirror: bool| {
        let (id, size) = art[index];
        let [w, h] = size.map(|v| v as f32);
        let [u, v, u2, v2] = src;
        let (l, r) = if mirror { (u2 - 0.5, u + 0.5) } else { (u + 0.5, u2 - 0.5) };
        let uv = Rect::from_min_max(pos2(l / w, (v + 0.5) / h), pos2(r / w, (v2 - 0.5) / h));
        b.p.image(id, b.rect([320. + x, y - above, 320. + right, bottom - above]), uv, C::WHITE);
    };
    let filled = ((CALL - fight.opening.min(CALL)) as f32 / 45.).min(1.);
    for (id, actor) in fight.actors.iter().enumerate() {
        let right = id == 1;
        let side = |a: f32, b: f32, top: f32, bottom: f32| if right { [a, top, b, bottom] } else { [-b, top, -a, bottom] };
        // Stretch only the straight run between the two silver fittings.
        let outside = half - 11.;
        image(0, [0., 0., 100., 42.], side(outside - 100., outside, 27., 69.), right);
        image(0, [100., 0., 220., 42.], side(98., outside - 100., 27., 69.), right);
        image(0, [220., 0., 264., 42.], side(54., 98., 27., 69.), right);
        let ratio = (actor.life as f32 / fight.mission.as_ref().map_or(fight.life, |m| m.max_life[id]) as f32).clamp(0., 1.);
        if ratio > 0. {
            image(if ratio <= 0.25 { 3 } else { 2 }, [1., 0., 14., 16.], side(57., 57. + (outside - 68.) * ratio * filled, 30., 47.), right);
        }
        let (a, row, b) = NAMES[actor.slot];
        let y = (20 * row) as f32;
        image(11, [a as f32, y, b as f32, y + 20.], side(outside - 15. - (b - a) as f32, outside - 15., 51., 71.), false);
        for j in 0..fight.target_wins {
            let x = 56. + 22. * j as f32;
            image(4, [0., 0., 27., 20.], side(x - 13., x + 14., 49., 69.), right);
            if j < fight.wins[id] {
                image(5, [0., 0., 16., 16.], side(x - 8., x + 8., 52., 68.), right);
            }
        }
    }
    image(1, [0., 0., 136., 62.], [-68., 9., 68., 71.], false);
    let left = fight.time_limit().saturating_sub(fight.time).div_ceil(60);
    let (text, late) = if fight.time_limit() == usize::MAX { ("\u{4}".into(), false) } else { (left.to_string(), left < 10) };
    let style = Style { face: TITLE, scale: [0.649; 2], ink: if late { board::RED } else { board::WHITE }, color: C::WHITE, add: !late };
    b.write(0, [320., 22.6 - above], style, &text);
    corners(b, fight, run, true);
}
const FIGHT: Shout = Shout { y: 226., ink: board::SLATE, grow: 3e-4, stretch: 0., drift: 12. };
const BATTLE: Shout = Shout { y: 150., ink: board::SLATE, grow: 2e-4, stretch: 0., drift: -3. };
const RESULT: Shout = Shout { y: 308., ink: board::GOLDEN, grow: 1.2e-4, stretch: 3., drift: 0. };
/// The call of a round and its result.
fn calls(b: &Board, fight: &Fight) {
    if fight.opening > 0 {
        let age = (CALL - fight.opening) as f32;
        let text = match called(fight) {
            Call::Battle(None) => "BA$l8TTLE".into(),
            Call::Battle(Some(n)) => format!("BA$l8TTLE {n}"),
            Call::Last => "FINAL BA$l8TTLE".into(),
        };
        b.shout(&text, BATTLE, age, age - (CALL - 12) as f32);
        b.shout("FI$l2GHT!!", FIGHT, age - 60., age - (CALL - 12) as f32);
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
fn blinks(tick: usize) -> bool {
    tick % 60 < 40
}
/// The scenes around a match.
fn scene(game: &Play, b: &Board, fight: &Fight, cut: Cut) {
    let [_, above] = b.beyond();
    let age = cut.tick as f32;
    corners(b, fight, &game.series, false);
    let line = super::voices::Bank::subtitle(&game.voices, cut, fight).filter(|_| game.settings.subtitle);
    if let Some(line) = line {
        let band = board::flat(0x19, 0x19, 0x33, 0x46);
        b.dim([0., 355., 80., 380.], band);
        b.fill([80., 355., 560., 380.], band);
        b.dim([640., 355., 560., 380.], band);
        b.text(SMALL, 0, [320., 357.], 1., tone(0x80, 0x80, 0x93, 0x80), line);
    }
    let y = if line.is_some() { 300. } else { 340. };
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
            if fight.match_over() {
                let score = match game.mode {
                    Mode::TimeAttack => time(game.series.elapsed),
                    Mode::Survival => format!("{} WINS", game.series.cleared),
                    _ => String::new(),
                };
                b.spaced(MIDDLE, 0, [320., 40. - above], &score);
                if game.new_record {
                    b.text(MIDDLE, 0, [320., 68. - above], 1., tone(0x80, 0x6c, 0x43, 0x80), "NEW RECORD!!");
                }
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
        Shot::Over(_) => {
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
fn practice(p: &Painter, screen: Rect, fight: &Fight, training: &super::practice::Training, marks: [Option<glam::Vec2>; 2]) {
    let s = (screen.width() / 640.).min(screen.height() / 448.);
    let half = (screen.width() * 0.5 / s).min(448.);
    let at = |x: f32, y: f32| pos2(screen.center().x + x * s, screen.top() + y * s);
    let left = 43. - half;
    let panel = Rect::from_min_max(at(left, 24.), at(left + 215., 87.));
    p.rect_filled(panel, 1., C::from_black_alpha(166));
    p.rect_stroke(panel, 1., 1.6 * s, C::from_gray(215));
    let cyan = C::from_rgb(65, 239, 240);
    let label = |x: f32, y: f32, size: f32, msg: &str, col| {
        let pos = at(x, y);
        let font = FontId::proportional(size * s);
        p.text(pos + vec2(s, s), Align2::LEFT_CENTER, msg, font, C::BLACK);
        p.text(pos, Align2::LEFT_CENTER, msg, font, col);
    };
    label(left + 6., 37., 17., "ATTACK DATA", C::YELLOW);
    // Practice currently applies the full damage in the attack table.
    label(left + 6., 56., 16., "DAMAGE :", cyan);
    label(left + 96., 56., 16., &format!("{}   ({}%)", fight.last_damage, fight.last_percent), C::WHITE);
    label(left + 6., 74., 16., "TOTAL :", cyan);
    label(left + 96., 74., 16., &fight.combo_damage.to_string(), C::WHITE);
    label(half - 193., 14., 18., "P R A C T I C E", C::WHITE);
    label(half - 292., 37., 17., "FREE STYLE", GOLD);
    label(half - 292., 58., 17., training.name(), C::WHITE);
    if training.hits > 1 {
        label(left + 6., 104., 18., &format!("{} HITS", training.hits), GOLD);
    }
    for (i, key) in training.history.iter().enumerate() {
        label(left + 6., 128. + 19. * i as f32, 15., key, if i == 0 { GOLD } else { C::WHITE });
    }
    if let crate::rules::Action::Strike(id) = fight.actors[0].action {
        let a = &fight.actors[0].style.strikes[id];
        label(half - 292., 80., 15., &format!("FRAME {} / {}    ACTIVE {}–{}", fight.actors[0].frame, a.duration, a.start, a.end), cyan);
    }

    for (hit, point) in fight.impacts.iter().zip(marks) {
        let (Some(hit), Some(point)) = (hit, point) else { continue };
        if hit.guarded {
            continue;
        }
        let pos = screen.min + vec2(point.x * screen.width(), point.y * screen.height());
        let alpha = ((Impact::TICKS - hit.age) as f32 / 7.).min(1.);
        let word = match hit.level {
            Level::High => Some(("HIGH", C::from_rgb(131, 38, 224))),
            Level::Mid => Some(("MID", C::from_rgb(255, 204, 8))),
            Level::Low => Some(("LOW", C::from_rgb(36, 148, 243))),
            Level::Unknown => None,
        };
        if let Some((msg, color)) = word {
            for j in 1..=12 {
                let d = j as f32;
                let bounds = Rect::from_center_size(pos, vec2(37. + d * 5., 10. + d * 2.2) * s);
                p.rect_filled(bounds, 10. * s, color.gamma_multiply(alpha * 0.15));
            }
            text(p, pos, 18. * s, msg, C::WHITE.gamma_multiply(alpha));
        }
        let sign = if hit.toward_attacker.dot(fight.actors[0].position - fight.actors[1].position) > 0. { 1. } else { -1. };
        let x = (pos.x + sign * (64. + 2. * hit.age as f32) * s).clamp(screen.left() + 18. * s, screen.right() - 18. * s);
        let y = pos.y - (27. + hit.age as f32 * 1.8) * s;
        let col = if hit.age < 16 { C::YELLOW } else { C::WHITE };
        text(p, pos2(x, y), 25. * s, &hit.damage.to_string(), col.gamma_multiply(alpha));
    }
}

pub fn paint(game: &mut Play, p: &Painter) -> Result<()> {
    if let Some(player) = &mut game.cinema {
        player.paint(p);
        return Ok(());
    }
    match game.screen {
        Screen::Mode => return menu::mode(game, p),
        Screen::Settings => return menu::settings(game, p),
        Screen::Records => return menu::records(game, p),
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
    let w = screen.width().min(screen.height() * 1.9);
    let s = (w / 1280.).min(screen.height() / 720.);
    let center = screen.center();
    let at = |x: f32, y: f32| center + vec2(x - 640., y - 360.) * s;
    let rect = |x, y, w, h| Rect::from_center_size(at(x, y), vec2(w, h) * s);
    let label = |x, y, sz, m: &str, col| text(p, at(x, y), sz * s, m, col);
    let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
    let mut art = std::mem::take(&mut game.art);
    let shown = (|| {
        let Some(fight) = &game.fight else { return Ok(false) };
        let gauges: Vec<Shown> = art.battle(&game.root)?.iter().map(|t| (t.id(), t.size())).collect();
        let mut b = Board::within(p, &mut art, &game.root, screen);
        if game.replay.current().is_some() {
            let [beyond, above] = b.beyond();
            b.fill([-beyond - 1., -above - 1., 641. + beyond, 28.], C::BLACK);
            b.fill([-beyond - 1., 419., 641. + beyond, 449. + above], C::BLACK);
            corners(&b, fight, &game.series, false);
            b.spaced(MIDDLE, 0, [480., 80.], "REPLAY");
            if blinks(game.tick) {
                b.spaced(SMALL, 0, [320., 421.], "PRESS START TO SKIP");
            }
        } else if let Some(cut) = game.cut {
            scene(game, &b, fight, cut);
            let edge = if matches!(cut.shot, Shot::Arena | Shot::Entrance(_)) { cut.tick.min(cut.duration(fight).saturating_sub(cut.tick + 1)) } else { cut.tick };
            p.rect_filled(p.screen, 0., C::from_black_alpha(150 - (edge * 150 / 12).min(150) as u8));
        } else {
            if !fight.training {
                battle(&mut b, fight, &gauges, &game.series);
                if !game.paused {
                    calls(&b, fight);
                }
                if game.versus.is_some() && fight.match_over() && fight.finished > 55 && blinks(game.tick) {
                    b.spaced(SMALL, 0, [320., 410.], "PRESS START");
                }
            }
            return Ok(false);
        }
        anyhow::Ok(true)
    })();
    game.art = art;
    if shown? {
        if game.paused {
            label(640., 340., 56., "PAUSE", GOLD);
        }
        return Ok(());
    }
    if let Some(fight) = &game.fight {
        if fight.training {
            if !game.paused {
                practice(p, screen, fight, &game.training, game.scene.as_ref().map(|scene| scene.effects.marks).unwrap_or_default());
            }
        } else {
            if let Some(m) = &fight.mission {
                let hint = if m.id == 0 {
                    format!("TRAINING      {}", ["A", "B", "K", "G", "A+G", "B+G", "CLEAR"][m.exercise.min(6)])
                } else if m.wall_goal() || m.air_goal() {
                    format!("{} COMBO HITS    {}", if m.wall_goal() { "WALL" } else { "AIR" }, m.goal_hits)
                } else if m.id % 58 == 3 {
                    format!("{} / 20 HITS", m.hits)
                } else if m.id == 91 {
                    "STAY ON YOUR FEET".into()
                } else if m.id % 58 == 10 {
                    format!("BOMB    P{}", m.bomb + 1)
                } else {
                    format!("BATTLE  {} / {}", game.campaign.wave + 1, game.campaign.encounter().battles.len())
                };
                label(640., 131., 22., &hint, GOLD);
            }
        }
        if game.paused && fight.training {
            use crate::rules::practice::CATEGORIES;
            let t = &game.training;
            let guide = &fight.actors[0].style.guide;
            let inactive = C::from_rgb(24, 39, 64);
            p.rect_filled(rect(640., 360., 980., 614.), 8., C::from_rgba_unmultiplied(5, 11, 28, 245));
            label(420., 99., 31., "COMMAND LIST", GOLD);
            label(866., 99., 22., &format!("B    Opponent    {}", t.name()), C::WHITE);
            for (i, name) in CATEGORIES.into_iter().chain(["Frames"]).enumerate() {
                let x = 224. + i as f32 * 104.;
                let active = t.tab == i;
                let enabled = guide.get(i).is_none_or(|rows| !rows.is_empty());
                p.rect_filled(rect(x, 157., 101., 42.), 3., if active { C::from_rgb(17, 85, 87) } else { inactive });
                label(
                    x,
                    157.,
                    21.,
                    name,
                    if active {
                        GOLD
                    } else if enabled {
                        C::WHITE
                    } else {
                        C::GRAY
                    },
                );
            }
            if let Some(entries) = guide.get(t.tab) {
                let first = t.cursor / 5 * 5;
                for (i, entry) in entries.iter().enumerate().skip(first).take(5) {
                    let y = 226. + (i - first) as f32 * 74.;
                    let selected = i == t.cursor;
                    p.rect_filled(rect(640., y, 934., 70.), 4., if selected { C::from_rgb(16, 78, 82) } else { inactive });
                    label(213., y, 23., &(i + 1).to_string(), if selected { GOLD } else { C::WHITE });
                    let line = |offset, value: &str, color| {
                        let size = 23. * s;
                        let size = size * (840. * s / kumite_sdk::text_width(value, size)).min(1.);
                        p.text(at(255., y + offset), Align2::LEFT_CENTER, value, FontId::proportional(size), color);
                    };
                    line(-15., &entry.name, if selected { GOLD } else { C::WHITE });
                    line(15., &entry.command, TEAM[0]);
                }
                label(406., 578., 20., &format!("Up / Down     {} of {}", t.cursor + 1, entries.len()), GOLD);
                label(860., 578., 20., "6 forward     2 down     + together     - hold", C::WHITE);
                if entries.get(t.cursor).is_some_and(|e| !e.inputs.is_empty()) {
                    label(892., 628., 20., "K    Play inputs", GOLD);
                }
            } else {
                let rows = super::practice::ROWS;
                for (x, heading) in [(430., "INPUT"), (650., "ACTIVE"), (807., "LENGTH"), (952., "DAMAGE")] {
                    label(x, 207., 20., heading, GOLD);
                }
                for (i, action) in t.moves.iter().skip(t.cursor * rows).take(rows).enumerate() {
                    let y = 246. + i as f32 * 36.;
                    if i % 2 == 0 {
                        p.rect_filled(rect(640., y, 784., 34.), 0., inactive);
                    }
                    label(430., y, 20., &action.input, C::WHITE);
                    label(650., y, 20., &format!("{}–{}", action.first, action.last), C::WHITE);
                    label(807., y, 20., &action.duration.to_string(), C::WHITE);
                    label(952., y, 20., &action.damage.to_string(), C::WHITE);
                }
                label(640., 578., 20., &format!("Up / Down     Page {} / {}", t.cursor + 1, t.moves.len().div_ceil(rows)), GOLD);
            }
            label(496., 628., 20., "Left / Right    Category       A    Reset       Start    Resume", C::WHITE);
        } else if game.paused {
            label(640., 340., 56., "PAUSE", GOLD)
        }
        return Ok(());
    }
    {
        p.rect_filled(screen, 0., INK);
        let background = match game.screen {
            Screen::Title => 12,
            _ => 20,
        };
        let image = game.art.image(&game.root, background)?;
        let area = if game.screen == Screen::Title { rect(640., 360., 960., 720.) } else { screen };
        p.image(image, area, uv, C::WHITE);
    }
    match game.screen {
        Screen::Title => {
            if game.tick % 90 < 74 {
                label(640., 475., 32., "PRESS START", GOLD)
            }
        }
        Screen::Master => {
            use crate::rules::master::{chapter, number, offer, PLACES};
            let c = &game.campaign;
            let hero = game.picks[0];
            let profile = &c.profile;
            let id = c.index;
            let n = chapter(id);
            let gold = profile.gold;
            let items = &c.book.weapons[hero];
            p.rect_filled(rect(640., 360., 1056., 650.), 4., C::from_black_alpha(197));
            label(640., 85., 38., if c.shop { "WEAPON SHOP" } else { "WEAPON MASTER" }, GOLD);
            label(640., 138., 23., &format!("{}       LV {}       {} EXP       {} GOLD", game.names[hero], profile.level(), profile.xp, gold), C::WHITE);
            if c.shop {
                for (i, item) in items.iter().enumerate() {
                    let x = 403. + 474. * (i / 6) as f32;
                    let y = 211. + 56. * (i % 6) as f32;
                    let status = if i == profile.weapon(hero) {
                        "EQUIPPED".into()
                    } else if profile.owned(hero, i) {
                        "OWNED".into()
                    } else if let Some(price) = offer(id, hero, i) {
                        format!("{price} G")
                    } else {
                        "NOT SOLD HERE".into()
                    };
                    let selected = c.item == i;
                    p.rect_filled(rect(x, y, 458., 53.), 2., if selected { C::from_rgb(38, 75, 132) } else { EDGE });
                    label(x, y - 11., if item.len() > 34 { 14. } else { 18. }, item, if selected { GOLD } else { C::WHITE });
                    label(x, y + 11., 15., &status, GOLD);
                }
                label(640., 636., 20., "START    BUY / EQUIP           BACK    RETURN", C::WHITE);
            } else if let (Some(run), Some(dungeon)) = (&c.run, &c.book.missions[id].dungeon) {
                use crate::rules::master::WIDTH;
                let point = |i: usize| (308. + (i % WIDTH) as f32 * 47., 193. + (i / WIDTH) as f32 * 38.);
                for (i, room) in dungeon.rooms.iter().enumerate() {
                    if room.is_none() {
                        continue;
                    }
                    let (x, y) = point(i);
                    if dungeon.neighbor(i, 1, 0).is_some() {
                        p.rect_filled(rect(x + 23.5, y, 47., 4.), 0., EDGE);
                    }
                    if dungeon.neighbor(i, 0, 1).is_some() {
                        p.rect_filled(rect(x, y + 19., 4., 38.), 0., EDGE);
                    }
                }
                for (i, room) in dungeon.rooms.iter().enumerate() {
                    if room.is_none() {
                        continue;
                    }
                    let (x, y) = point(i);
                    let cleared = run.visited & (1 << i) != 0;
                    let (color, mark) = if run.position == i {
                        (TEAM[0], "P1")
                    } else if dungeon.boss == i {
                        (TEAM[1], "B")
                    } else if cleared {
                        (C::from_rgb(33, 107, 89), "·")
                    } else {
                        (EDGE, "?")
                    };
                    if run.cursor == i {
                        p.rect_filled(rect(x, y, 41., 35.), 3., GOLD);
                    }
                    p.rect_filled(rect(x, y, 35., 29.), 2., color);
                    label(x, y, 16., mark, C::WHITE);
                }
                label(851., 214., 26., &c.book.map[16 + id % PLACES], GOLD);
                label(851., 266., 21., &format!("LIFE  {}%       ROOMS  {}", 100 * c.life / LIFE, run.visited.count_ones() - 1), C::WHITE);
                label(851., 301., 20., &format!("{} EXP      {} GOLD", run.xp, run.gold), C::WHITE);
                label(851., 377., 20., "B   BOSS        ?   UNEXPLORED", GOLD);
                if run.position != run.cursor {
                    let b = c.encounter().battles[0];
                    let slot = b.opponent(hero, id * 7 + run.cursor);
                    label(851., 452., 28., &game.names[slot], C::WHITE);
                    label(851., 488., 19., &format!("{} BATTLES", c.encounter().battles.len()), GOLD);
                } else {
                    label(851., 452., 19., "CHOOSE AN ADJACENT ROOM", C::WHITE);
                }
                label(640., 636., 20., "D-PAD    MOVE         START    FIGHT         BACK    LEAVE DUNGEON", C::WHITE);
            } else {
                let prefix = if id >= PLACES { "EXTRA MISSION" } else { "MISSION" };
                label(640., 199., 26., &format!("{}    ·    {}", c.book.map[n], c.book.titles[n]), GOLD);
                label(640., 246., 18., &format!("{prefix}   {}     ·     {}", number(id), if profile.done(id) { "CLEARED" } else { "AVAILABLE" }), C::WHITE);
                label(640., 295., 34., &format!("‹    {}    ›", c.book.map[16 + id % PLACES]), GOLD);
                p.paragraph(at(640., 386.), c.book.objectives[id].clone(), 23. * s, 827. * s, C::WHITE);
                if let Some(name) = items.get(profile.weapon(hero)) {
                    label(640., 484., 20., &format!("EQUIPPED    {name}"), GOLD);
                }
                let completed = (0..2 * PLACES).filter(|&i| profile.done(i)).count();
                label(640., 528., 20., &format!("{completed} / {}   MISSIONS COMPLETE", 2 * PLACES), C::WHITE);
                let hint =
                    if c.book.missions[id].dungeon.is_some() { "START    ENTER DUNGEON         A    SHOP         BACK    FIGHTER" } else { "START    FIGHT         A    SHOP         BACK    FIGHTER" };
                label(640., 636., 20., hint, C::WHITE);
            }
            label(640., 580., 20., &c.message, GOLD);
        }
        Screen::TeamSize => {
            label(640., 110., 42., game.mode.label(), GOLD);
            p.rect_filled(rect(640., 340., 550., 254.), 3., C::from_black_alpha(200));
            label(640., 272., 27., "FIGHTERS PER TEAM", C::WHITE);
            label(640., 365., 68., &format!("‹     {}     ›", game.team_size), GOLD);
            label(640., 570., 23., "Select team size and press Start", C::WHITE);
        }
        Screen::Mode | Screen::Settings | Screen::Records | Screen::Roster | Screen::Arena | Screen::Meeting | Screen::Fight => {}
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
