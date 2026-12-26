//! What a finished run of Survival, Time Attack or Team Battle came to, over its fighter posing at home
//! (`0x265698`, `0x268948`, `0x2682b8`, `docs/soulcalibur2.md`).
use super::{
    board::{self, flat, tone, Board, Style, MIDDLE, SLATE, SMALL, TITLE},
    records::List,
    rules::{route, Fight},
    Mode, Pick, Play, Shot, STAGES,
};
use anyhow::{Context, Result};
use glam::Vec3;
use kumite_sdk::{scene::Scene as Camera, ui::Color32 as C};
use ok_soulcalibur2_converter::FIGHTER_IDS;
use std::f32::consts::TAU;

/// How long the result stays by itself, and GAME OVER after it.
pub(super) const STAY: usize = 10_800;
pub(super) const PARTING: usize = 480;
/// The first of the beaten or of the team is shown then, and one more after so many ticks.
const FIRST: usize = 60;
const NEXT: usize = 7;
/// The sums follow so long after the last.
const SUM: usize = 70;

/// The camera of a pose (`0x41b368`, `0x16c4f8`): how near it comes, how far below the head it looks at last, and where
/// it stands around the fighter, in turns.
struct Path {
    near: f32,
    low: f32,
    around: f32,
}
fn path(id: u8) -> Path {
    let (near, low, around) = match id {
        3 => (1.2, 0.1, 0.1806),
        11 => (1.2, 0.1, 0.),
        13 => (1.1, 0.2, 0.),
        21 => (1.5, 0.1, -0.1667),
        22 | 23 => (1.2, 0.12, 0.0417),
        _ => (1.8, 0.1, 0.),
    };
    Path { near, low, around }
}
/// Where the camera is on its way; every tick takes it a part of the rest.
#[derive(Clone, Copy)]
pub(super) struct Lens {
    tick: usize,
    at: Vec3,
    around: f32,
    distance: f32,
}
impl Lens {
    pub fn follow(last: Option<Self>, id: u8, tick: usize, head: Vec3, yaw: f32) -> Self {
        let path = path(id);
        let facing = yaw / TAU;
        let mut lens = last.filter(|l| l.tick <= tick).unwrap_or(Self {
            tick,
            at: head - Vec3::Y,
            // (the paths that turn begin on their own side)
            around: facing
                + if id == 3 {
                    -0.0028
                } else if id == 21 {
                    0.0278
                } else {
                    0.1111
                },
            distance: 2.,
        });
        let goal = head - Vec3::Y * path.low;
        for _ in lens.tick..tick {
            lens.at += (goal.with_y(goal.y.min(2.)) - lens.at) * 0.06;
            let turn = facing - path.around - lens.around;
            lens.around += (turn - turn.round()) * 0.015;
            lens.distance += (path.near - lens.distance) * 0.008;
        }
        Self { tick, ..lens }
    }
    pub fn camera(self) -> Camera {
        let (sin, cos) = (self.around * TAU).sin_cos();
        let mut cam = Camera::new((self.at + Vec3::new(sin, 0., cos) * self.distance).to_array(), self.at.to_array(), 0.63);
        cam.clip = [0.1, 10000.];
        cam
    }
}

impl Play {
    /// Whether the run ends with its result: a lost one does so only in Survival.
    pub(super) fn counted(&self) -> bool {
        match self.series.finished {
            Some(winner) => self.mode == Mode::Survival || winner == 0 && matches!(self.mode, Mode::TimeAttack | Mode::Team),
            None => false,
        }
    }
    /// The run's first fighter alone in the arena they prefer; the last opponent, unseen, decides how high the camera looks.
    pub(super) fn pose(&mut self, hero: Pick) -> Result<()> {
        let id = FIGHTER_IDS[hero.fighter];
        let stage = route::home(id);
        let mut fight = Fight::equipped(&self.root, [hero.fighter, self.picks[1]], stage, [0; 2])?;
        let actor = &mut fight.actors[0];
        // (these three stand a little apart)
        let (at, turn) = match id {
            3 => (Vec3::X * -0.1, 0.),
            11 => (Vec3::Z * -0.04, 0.305),
            23 => (Vec3::ZERO, 0.2778),
            _ => (Vec3::ZERO, 0.),
        };
        (actor.position, actor.yaw) = (at, turn * TAU);
        let take = actor.style.result;
        fight.actors[0].elevation = fight.floor_height(at).unwrap_or(0.);
        let r = super::Sdk::default();
        let arena = super::view::Preview::load(&self.root, &r, stage, self.polished)?;
        self.scene = Some(super::view::Scene::load(&self.root, &r, arena, &fight.actors, &[hero.outfit, 0])?);
        self.stage = STAGES.iter().position(|&s| s == stage).context("no home")?;
        self.fight = Some(fight);
        self.cut = Some(super::Cut { shot: Shot::Result, tick: 0, take });
        Ok(())
    }
}

/// As the result writes a time.
fn time(ticks: u32) -> String {
    format!("{:02}'{:02}''{:02}", ticks / 3600, ticks / 60 % 60, ticks % 60 * 100 / 60)
}
/// Letters of the middle face, `y` their middle.
fn line(b: &Board<'_>, across: i8, [x, y]: [f32; 2], scale: f32, color: C, text: &str) {
    b.text(MIDDLE, across, [x, y - 12.5 * scale], scale, color, text);
}
/// The red bar under a line of a width: black above, red below, leaning.
fn bar(b: &Board<'_>, [x, y]: [f32; 2], wide: f32) {
    const PARTS: usize = 6;
    for i in 0..PARTS {
        let at = |i: usize| i as f32 / PARTS as f32;
        let edge = |t: f32, side: f32| {
            let (x, y) = (x + side * wide * 0.5 - 4. + 8. * t, y + 2.4 + 12. * t);
            b.rect([x, y, x, y]).min
        };
        let (top, low, t) = (at(i), at(i + 1), (i as f32 + 0.5) / PARTS as f32);
        b.p.polygon(vec![edge(top, -1.), edge(top, 1.), edge(low, 1.), edge(low, -1.)], flat((192. * t) as u8, 0, 0, (64. + 64. * t) as u8));
    }
}
/// A time against the record, the first line's middle at `y`.
pub(super) fn against(b: &Board<'_>, y: f32, what: &str, ticks: u32, record: u32) {
    let first = format!("{what}  {}", time(ticks));
    let wide = b.width(MIDDLE, 1.2, &first);
    b.fill([320. - wide * 0.5 - 32., y - 32.6, 320. + wide * 0.5 + 32., y + 75.4], flat(0, 0, 0x80, 0x20));
    bar(b, [320., y], wide + 8.);
    line(b, 0, [320., y], 1.2, C::WHITE, &first);
    let second = format!("RECORD TIME  {}", time(record));
    line(b, 0, [320., y + 30.], 0.8, tone(0x80, 0x80, 0, 0x80), &second);
    let sign = match ticks.cmp(&record) {
        std::cmp::Ordering::Less => "-",
        std::cmp::Ordering::Equal => " ",
        std::cmp::Ordering::Greater => "+",
    };
    let right = 320. + b.width(MIDDLE, 0.8, &second) * 0.5;
    line(b, 1, [right, y + 50.], 0.8, tone(0, 0x80, 0, 0x80), &format!("{sign}{}", time(ticks.abs_diff(record))));
}
fn portrait(b: &mut Board<'_>, fighter: usize, [x, y]: [f32; 2]) -> Result<()> {
    b.fill([x + 7., y + 7., x + 63., y + 63.], C::from_black_alpha(0x80));
    b.tile(super::menu::tile(fighter, 0), [x, y, x + 57., y + 57.], C::WHITE)
}
fn plate(b: &mut Board<'_>, game: &Play, fighter: usize, [x, y]: [f32; 2]) -> Result<()> {
    b.fill([x, y, x + 308., y + 76.], C::from_black_alpha(0xb3));
    portrait(b, fighter, [x + 10., y + 10.])?;
    let name = b.written(fighter, &game.names[fighter]).to_owned();
    b.write(-1, [x + 76., y + 26.5], Style { face: TITLE, scale: [0.5; 2], ink: SLATE, color: C::WHITE, add: false }, &name);
    Ok(())
}

pub(super) fn paint(b: &mut Board<'_>, game: &Play, list: List, tick: usize) -> Result<()> {
    let run = &game.series;
    let hero = run.teams[0].first().map_or(game.picks[0], |p| p.fighter);
    b.p.rect_filled(b.p.screen, 0., flat(0, 0x25, 0, 0x13));
    let shown = |i: usize| tick > FIRST + NEXT * i;
    let sum = |count: usize| tick > SUM + NEXT * count;
    let mut record = game.new_record;
    let heading = match list.mode() {
        Mode::Survival => {
            plate(b, game, hero, [332., 334.])?;
            let beaten: Vec<_> = game.ranking(list).into_iter().map(|(f, _)| (f, run.beaten.iter().filter(|&&b| b == f).count())).filter(|b| b.1 > 0).collect();
            for (i, &(fighter, count)) in beaten.iter().enumerate().filter(|&(i, _)| shown(i)) {
                let [x, y] = [68. + 72. * (i % 8) as f32, 116. + 82. * (i / 8) as f32];
                portrait(b, fighter, [x - 28., y - 28.])?;
                b.text(SMALL, 0, [x, y + 30.], 1., C::WHITE, &count.to_string());
            }
            if sum(beaten.len()) {
                let wins = run.beaten.len().to_string();
                let parts = [("TOTAL  ", C::WHITE), (&wins, tone(0, 0x50, 0x40, 0x80)), ("  WINS", C::WHITE)];
                let wide: f32 = parts.iter().map(|p| b.width(MIDDLE, 1.2, p.0)).sum();
                b.fill([164. - wide * 0.5, 334., 204. + wide * 0.5, 410.], flat(0, 0, 0x80, 0x20));
                bar(b, [184., 362.], wide + 8.);
                let mut x = 184. - wide * 0.5;
                for (text, color) in parts {
                    line(b, -1, [x, 362.], 1.2, color, text);
                    x += b.width(MIDDLE, 1.2, text);
                }
                line(b, 0, [184., 392.], 0.8, tone(0x80, 0x80, 0, 0x80), &format!("TOTAL TIME  {}", time(run.elapsed)));
            }
            line(b, 0, [320., 73.], 0.9, C::WHITE, &super::menu::variant(list.mode(), list.variant()).to_uppercase());
            "SURVIVAL RESULT"
        }
        Mode::Team => {
            let team = &run.teams[0];
            for (i, member) in team.iter().enumerate().filter(|&(i, _)| shown(i)) {
                plate(b, game, member.fighter, [25. + 66. * i as f32, 83. + 86. * i as f32])?;
            }
            if sum(team.len()) {
                let text = format!("CLEAR TIME  {}", time(run.elapsed));
                bar(b, [320., 377.], b.width(MIDDLE, 1.2, &text) + 8.);
                line(b, 0, [320., 377.], 1.2, C::WHITE, &text);
            }
            "TEAM BATTLE RESULT"
        }
        _ => {
            let best = run.rival.last().copied().unwrap_or_default();
            record = run.elapsed < best;
            if sum(0) {
                against(b, 327., "TOTAL TIME", run.elapsed, best);
            }
            plate(b, game, hero, [166., 186.])?;
            line(b, 0, [320., 73.], 0.9, C::WHITE, &super::menu::variant(list.mode(), list.variant()).to_uppercase());
            "TIME ATTACK RESULT"
        }
    };
    let [beyond, _] = b.beyond();
    b.fill([-beyond, 26., 640. + beyond, 58.], C::from_black_alpha(0xc0));
    let golden = Style { face: TITLE, scale: [0.5; 2], ink: board::GOLDEN, color: C::WHITE, add: false };
    let extra = if list.extra() { "EXTRA " } else { "" };
    b.write(0, [320., 30.5], golden, &format!("{extra}{heading}"));
    if record && tick < FIRST {
        b.write(0, [320., 112.], Style { scale: [0.7; 2], ink: if tick & 2 == 0 { board::GOLDEN } else { board::RED }, ..golden }, "NEW RECORD!!");
    }
    if let Some(entry) = &game.entry {
        entry.paint(b);
    } else if super::hud::blinks(tick) {
        b.spaced(SMALL, 0, [320., 410.], "PRESS START TO SKIP");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_are_written_as_the_result_writes_them() {
        assert_eq!([72_459, 161, 0].map(time), ["20'07''65", "00'02''68", "00'00''00"]);
    }
    #[test]
    fn the_camera_comes_near_and_stops_in_front() {
        let head = Vec3::new(0., 1.5, 0.);
        let first = Lens::follow(None, 1, 0, head, 0.);
        assert!(first.distance == 2. && (first.at.y - 0.5).abs() < 1e-3);
        let last = Lens::follow(Some(first), 1, 2000, head, 0.);
        assert!((last.distance - 1.8).abs() < 1e-3 && (last.at.y - 1.4).abs() < 1e-3 && last.around.abs() < 1e-3);
        // A step at a time or all at once.
        let slow = (1..=300).fold(first, |l, t| Lens::follow(Some(l), 1, t, head, 0.));
        assert!((slow.distance - Lens::follow(Some(first), 1, 300, head, 0.).distance).abs() < 1e-4);
    }
}
