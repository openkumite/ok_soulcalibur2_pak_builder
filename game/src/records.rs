//! The best run of each fighter in each mode, how often each was used, and the pages of Options that list them (`docs/soulcalibur2.md`).
use super::{
    board::{flat, tone, Board, MIDDLE, SLATE, SMALL, TITLE},
    menu::{backs, clouds, foot},
    Mode, Play, Screen,
};
use anyhow::Result;
use kumite_sdk::{
    ui::{Color32 as C, Painter},
    Key,
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum List {
    Arcade,
    Standard,
    Alternative,
    Extreme,
    Survival,
    Team,
}
impl List {
    pub fn of(mode: Mode, variant: usize) -> Option<Self> {
        Some(match mode {
            Mode::Arcade => Self::Arcade,
            Mode::TimeAttack => [Self::Standard, Self::Alternative, Self::Extreme][variant],
            Mode::Survival => Self::Survival,
            Mode::Team => Self::Team,
            _ => return None,
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Run {
    /// 0: not known, of a Survival run kept before its time was.
    pub ticks: u32,
    /// Survival's wins, a team's members.
    pub count: u32,
    /// Empty: the fighter's own.
    pub name: String,
}
/// The fighters as the original ranks them before anyone has played, each a minute behind the one before (`0x4526b8`).
/// The order after Necrid is that of the program's list; it shows them once they are unlocked.
const ORDER: [usize; 24] = [13, 14, 15, 17, 0, 2, 4, 10, 7, 8, 3, 11, 6, 23, 16, 5, 1, 9, 18, 12, 19, 20, 21, 22];
fn preset(place: usize) -> Run {
    Run { ticks: 72_459 + 3600 * place as u32, count: 3, name: String::new() }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Records {
    /// By `List` and fighter.
    best: [Vec<Option<Run>>; 6],
    uses: Vec<u32>,
    /// VS Battle's won, lost and drawn matches.
    versus: Vec<[u32; 3]>,
    /// The ticks each stage of the best run of a Time Attack course ended at.
    splits: [Vec<u32>; 3],
    pub played: u32,
    // As they were kept until 0.1.0: each fighter's fewest ticks, and Survival's ten best (the fighter and the wins).
    #[serde(skip_serializing)]
    time_attack: Vec<(u32, String)>,
    #[serde(skip_serializing)]
    alternative: Vec<(u32, String)>,
    #[serde(skip_serializing)]
    extreme: Vec<(u32, String)>,
    #[serde(skip_serializing)]
    survival: Vec<(usize, u32, String)>,
}
impl Records {
    pub fn load() -> Self {
        super::saved::<Self>("records").renewed()
    }
    fn renewed(mut self) -> Self {
        for list in &mut self.best {
            list.resize(ORDER.len(), None);
        }
        self.uses.resize(ORDER.len(), 0);
        self.versus.resize(ORDER.len(), [0; 3]);
        for (list, old) in [(List::Standard, std::mem::take(&mut self.time_attack)), (List::Alternative, std::mem::take(&mut self.alternative)), (List::Extreme, std::mem::take(&mut self.extreme))] {
            for (best, (ticks, _)) in self.best[list as usize].iter_mut().zip(old) {
                if best.is_none() && ticks != u32::MAX {
                    *best = Some(Run { ticks, ..Run::default() });
                }
            }
        }
        // (the best first)
        for (fighter, count, _) in std::mem::take(&mut self.survival) {
            if let Some(best @ None) = self.best[List::Survival as usize].get_mut(fighter)
                && count > 0
            {
                *best = Some(Run { count, ..Run::default() });
            }
        }
        self
    }
    /// What a player has done with a fighter.
    pub fn best(&self, list: List, fighter: usize) -> Option<&Run> {
        self.best[list as usize].get(fighter)?.as_ref()
    }
    /// Whether the run is the fighter's best.
    pub fn enter(&mut self, list: List, fighter: usize, run: Run) -> bool {
        let Some(place) = ORDER.iter().position(|&f| f == fighter) else { return false };
        let worth = |r: &Run| (Reverse(if list == List::Survival { r.count } else { 0 }), r.ticks);
        let better = worth(&run) < worth(self.best(list, fighter).unwrap_or(&preset(place)));
        if better {
            self.best[list as usize][fighter] = Some(run);
        }
        better
    }
    pub fn sign(&mut self, list: List, fighter: usize, name: &str) {
        if let Some(Some(run)) = self.best[list as usize].get_mut(fighter) {
            name.clone_into(&mut run.name);
        }
    }
    /// The best run of a Time Attack course, stage by stage; before there is one, twenty minutes shared out evenly.
    pub fn course(&self, variant: usize, stages: u32) -> Vec<u32> {
        let kept = &self.splits[variant];
        if kept.len() == stages as usize {
            return kept.clone();
        }
        (1..=stages).map(|n| if n == stages { preset(0).ticks } else { 72_000 * n / stages }).collect()
    }
    /// A finished course, kept if it was faster than the best.
    pub fn finish(&mut self, variant: usize, splits: &[u32]) {
        if splits.last() < self.course(variant, splits.len() as u32).last() {
            self.splits[variant] = splits.to_vec();
        }
    }
    pub fn used(&mut self, fighter: usize) {
        if let Some(n) = self.uses.get_mut(fighter) {
            *n += 1;
        }
    }
    /// How a match of VS Battle ended for its fighter: 0 won, 1 lost, 2 drawn.
    pub fn met(&mut self, fighter: usize, how: usize) {
        if let Some(n) = self.versus.get_mut(fighter) {
            n[how] += 1;
        }
    }
    /// The fighters there are, the best first.
    pub fn ranking(&self, list: List, available: impl Fn(usize) -> bool) -> Vec<(usize, Run)> {
        let mut rows: Vec<_> = ORDER.iter().enumerate().filter(|&(_, &f)| available(f)).map(|(i, &f)| (f, self.best(list, f).cloned().unwrap_or_else(|| preset(i)))).collect();
        rows.sort_by_key(|(_, r)| (Reverse(if list == List::Survival { r.count } else { 0 }), r.ticks));
        rows
    }
}

#[derive(Clone, Copy)]
enum Page {
    Used,
    Versus,
    Of(List),
}
/// The page's name, what it is, and its number: those between are the additional modes', hidden until there are any.
const PAGES: [(&str, &str, u8, Page); 8] = [
    ("Character Data", "Record for character usage.", 1, Page::Used),
    ("Arcade", "Record for the Arcade Mode.", 2, Page::Of(List::Arcade)),
    ("VS Battle", "Record for the VS Battle Mode.", 4, Page::Versus),
    ("Time Attack -Standard-", "Record for the Time Attack Mode.\n(Standard)", 6, Page::Of(List::Standard)),
    ("Time Attack -Alternative-", "Record for the Time Attack Mode.\n(Alternative)", 7, Page::Of(List::Alternative)),
    ("Time Attack -Extreme-", "Record for the Time Attack Mode.\n(Extreme)", 8, Page::Of(List::Extreme)),
    ("Survival", "Record for the Survival Mode.", 12, Page::Of(List::Survival)),
    ("Team Battle", "Record for the Team Battle Mode.", 16, Page::Of(List::Team)),
];
const LINES: usize = 10;

pub(super) fn ordinal(n: usize) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

impl Play {
    fn known(&self) -> usize {
        (0..self.names.len()).filter(|&f| self.available(f)).count()
    }
    pub(super) fn records_key(&mut self, key: Key) {
        let lowest = self.known().saturating_sub(LINES);
        match key {
            Key::Left => (self.row, self.top) = ((self.row + PAGES.len() - 1) % PAGES.len(), 0),
            Key::Right => (self.row, self.top) = ((self.row + 1) % PAGES.len(), 0),
            Key::Up => self.top = self.top.saturating_sub(1),
            Key::Down => self.top = (self.top + 1).min(lowest),
            _ if backs(key) => self.screen = Screen::Mode,
            _ => {}
        }
    }
    pub(super) fn ranking(&self, list: List) -> Vec<(usize, Run)> {
        self.records.ranking(list, |f| self.available(f))
    }
}

/// Figures as far apart as the original sets them; `across` as in `Board::text`.
pub(super) fn figures(b: &Board<'_>, across: i8, [x, y]: [f32; 2], text: &str) {
    let letters = text.as_bytes();
    let step = |i: usize| match (letters[i], letters.get(i + 1)) {
        (b'\'', Some(b'\'')) => 4.,
        (b'\'', _) => 8.,
        (a, Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => 14.,
        _ => 10.,
    };
    let wide: f32 = (0..letters.len()).map(step).sum();
    let mut x = x - wide * f32::from(across + 1) * 0.5;
    for (i, &c) in letters.iter().enumerate() {
        b.cell(SMALL, [x, y], 1., C::WHITE, c);
        x += step(i);
    }
}
/// As the original's tables write a time.
fn time(ticks: u32) -> String {
    super::hud::time(ticks).replace('"', "''")
}

pub(super) fn paint(game: &mut Play, p: &Painter) -> Result<()> {
    let (title, help, number, page) = PAGES[game.row];
    let known = |f: &usize| game.available(*f);
    let share = |part: u32, of: u32| format!("{:.1}%", part as f32 * 100. / of.max(1) as f32);
    let names = &game.names;
    // Each column's heading and width, and how its values lie in it. A row begins with who it is about.
    let (columns, rows): (Vec<(&str, f32, i8)>, Vec<Vec<String>>) = match page {
        Page::Used => {
            let all = game.records.uses.iter().sum();
            let mut rows: Vec<_> = ORDER.into_iter().filter(known).map(|f| (f, game.records.uses[f])).collect();
            rows.sort_by_key(|r| Reverse(r.1));
            (vec![("Ratio", 84., 1), ("Total", 70., 1)], rows.into_iter().map(|(f, n)| vec![names[f].clone(), share(n, all), n.to_string()]).collect())
        }
        Page::Versus => {
            let mut rows: Vec<_> = ORDER.into_iter().filter(known).map(|f| (f, game.records.versus[f])).collect();
            // (won over played, compared without fractions)
            rows.sort_by(|(_, a), (_, b)| (b[0] * a.iter().sum::<u32>().max(1)).cmp(&(a[0] * b.iter().sum::<u32>().max(1))));
            let line = |f: usize, n: [u32; 3]| [names[f].clone(), share(n[0], n.iter().sum())].into_iter().chain(n.map(|n| n.to_string())).collect();
            (vec![("Win Ratio", 87., 1), ("Win", 54., 1), ("Lose", 56., 1), ("Draw", 58., 1)], rows.into_iter().map(|(f, n)| line(f, n)).collect())
        }
        Page::Of(list) => {
            let rows = game.ranking(list).into_iter().map(|(f, run)| {
                let ticks = if run.ticks == 0 { String::new() } else { time(run.ticks) };
                let name = if run.name.is_empty() { names[f].clone() } else { run.name };
                let count = run.count.to_string();
                match list {
                    List::Team => vec![count, ticks, name],
                    List::Survival => vec![names[f].clone(), count, ticks, name],
                    _ => vec![names[f].clone(), ticks, name],
                }
            });
            let columns = if list == List::Survival { vec![("Wins", 43., 1), ("Time", 96., 0), ("Player Name", 140., 0)] } else { vec![("Clear Time", 101.6, 0), ("Player Name", 140., 0)] };
            (columns, rows.collect())
        }
    };
    let who = match page {
        Page::Of(List::Team) => ("Team Members", 140., 0),
        Page::Versus => ("Character", 112., 0),
        _ => ("Character", 140., 0),
    };
    let columns: Vec<_> = [("Rank", 50., 0), who].into_iter().chain(columns).collect();
    let gap = (512. - columns.iter().map(|c| c.1).sum::<f32>()) / (columns.len() - 1) as f32;
    let last = rows.len().saturating_sub(LINES);
    let top = game.top.min(last);

    let mut b = Board::new(p, &mut game.art, &game.root);
    clouds(&mut b, game.tick)?;
    let [beyond, _] = b.beyond();
    b.window([-beyond - 29., 25., 669. + beyond, 59.]);
    b.text(MIDDLE, -1, [46., 33.], 1., C::WHITE, "Records");
    b.text(SMALL, -1, [149., 36.], 1., C::WHITE, &format!("({title})"));
    b.window([49., 93., 591., 347.]);
    b.fill([50., 117.4, 590., 119.4], C::WHITE);
    let shade = flat(0x80, 0x40, 0x40, 0x20);
    let mut left = 64.;
    for (i, &(heading, wide, across)) in columns.iter().enumerate() {
        let middle = left + wide * 0.5 - 2.;
        b.fill([left, 100., left + wide, 114.4], shade);
        b.text(MIDDLE, 0, [middle, 98.75], 0.8, tone(0x78, 0x30, 0x18, 0x80), heading);
        for (line, values) in rows.iter().enumerate().skip(top).take(LINES) {
            let y = 21.757 * (line - top) as f32;
            b.fill([left, 122.4 + y, left + wide, 142.1 + y], shade);
            let at = [middle, 124.1 + y];
            let text = if i == 0 { &ordinal(line + 1) } else { &values[i - 1] };
            if across == 1 {
                b.text(SMALL, 1, [left + wide, at[1]], 1., C::WHITE, text);
            } else if text.contains('\'') {
                figures(&b, 0, at, text);
            } else {
                b.text(SMALL, 0, at, 1., C::WHITE, text);
            }
        }
        left += wide + gap;
    }
    for line in 1..LINES {
        let y = 142.2 + 21.757 * (line - 1) as f32;
        b.fill([64., y, 576., y + 2.], C::WHITE);
    }
    if super::hud::blinks(game.tick) {
        let arrow = |points: [[f32; 2]; 3]| b.p.polygon(points.map(|[x, y]| b.rect([x, y, x, y]).min).to_vec(), C::WHITE);
        arrow([[33., 220.], [47., 207.], [47., 233.]]);
        arrow([[607., 220.], [593., 233.], [593., 207.]]);
        if top > 0 {
            arrow([[320., 72.], [334., 84.], [306., 84.]]);
        }
        if top < last {
            arrow([[320., 364.], [306., 351.], [334., 351.]]);
        }
    }
    let seconds = game.records.played / 60;
    b.text(SMALL, -1, [46., 355.], 1., C::WHITE, "Total Play Time");
    figures(&b, -1, [228., 355.], &format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60));
    b.text(SMALL, -1, [478., 355.], 1., C::WHITE, "Page");
    b.text(SMALL, 1, [590., 355.], 1., C::WHITE, &format!("{number}/17"));
    foot(&mut b, if help.contains('\n') { 378. } else { 392. });
    b.foot(help, false);
    Ok(())
}

/// The record of the ranking's pictures.
const PICTURES: usize = 6;
/// How far the lines lie apart while they come down, and the first three at last.
const APART: [f32; 2] = [116., 100.];
/// Where a line comes in, and where it stays as the first.
const TOP: f32 = 120.;
/// A line is seen from this far above its place, waiting there while its halves come together.
const EARLY: f32 = 24.;
const REST: usize = 300;
const FADE: usize = 32;
/// How far the lines come down, two units a tick.
fn way(count: usize) -> f32 {
    APART[0] * count.saturating_sub(2) as f32 + APART[1] * count.saturating_sub(1).min(1) as f32 + EARLY
}
/// How long the ranking of so many lasts.
pub(super) fn ranked(count: usize) -> usize {
    (way(count) * 0.5) as usize + REST
}
/// Where line `i` of `count` is, and for how long it has been seen.
fn place(i: usize, count: usize, tick: usize) -> (f32, f32) {
    let come = (2. * tick as f32).min(way(count)) - EARLY;
    let second = TOP + come - APART[0] * count.saturating_sub(2) as f32;
    let y = if i == 0 { second - APART[1] * count.saturating_sub(1).min(1) as f32 } else { second + APART[usize::from(way(count) - EARLY <= come)] * (i - 1) as f32 };
    (y.max(TOP), (y - TOP + EARLY) * 0.5)
}
/// The best runs over the arena after a mode, from the last to the first.
pub(super) fn ranking(game: &Play, b: &mut Board<'_>, list: List, tick: usize) -> Result<()> {
    let [beyond, above] = b.beyond();
    let rows = game.ranking(list);
    let left = ranked(rows.len()).saturating_sub(tick + 1).min(FADE) as f32 / FADE as f32;
    for (i, (fighter, run)) in rows.iter().enumerate() {
        let (y, age) = place(i, rows.len(), tick);
        if age < 0. || y > 480. + above {
            continue;
        }
        let seen = (age / 32.).min(1.) * left;
        let apart = 25. * (12. - age).max(0.);
        for x in [-apart, apart].into_iter().take(if apart > 0. { 2 } else { 1 }) {
            let whole = C::WHITE.gamma_multiply(seen);
            let dark = C::from_black_alpha((0x86 as f32 * seen) as u8);
            for (r, from) in [([0., 641.], [0., 640.]), ([-beyond, 0.], [0., 1.]), ([641., 641. + beyond], [639., 640.])] {
                b.picture([PICTURES, 0, 0], [x + r[0], y, x + r[1], y + 80.], [from[0], 0., from[1], 79.], whole)?;
            }
            b.light(PICTURES, 2, [x + 128., y - 2., x + 641., y + 25.], [0., 0., 512., 26.], whole)?;
            b.fill([x + 143., y + 56., x + 199., y + 64.], dark);
            b.fill([x + 199., y, x + 207., y + 64.], dark);
            b.tile(super::menu::tile(*fighter, 0), [x + 135., y - 8., x + 200., y + 57.], whole)?;
            let name = super::board::Style { face: TITLE, scale: [0.7; 2], ink: SLATE, color: whole, add: false };
            for (off, color) in [(4., C::from_black_alpha((0xc0 as f32 * seen) as u8)), (0., whole)] {
                b.text(MIDDLE, 1, [x + 109. + off, y + 1. + off], 1., color, &ordinal(i + 1));
                let text = b.written(*fighter, &game.names[*fighter]).to_owned();
                if off > 0. {
                    b.text(TITLE, -1, [x + 220. + off, y - 20.75 + off], 0.7, color, &text);
                } else {
                    b.write(-1, [x + 220., y - 20.75], name, &text);
                }
            }
            let what = if list == List::Survival { format!("Wins : {}", run.count) } else { format!("Clear Time : {}", super::hud::time(run.ticks)) };
            b.text(MIDDLE, -1, [x + 239.2, y + 23.2], 0.8, whole, &what);
        }
    }
    // (the strip under the head has the color of the mode's flames)
    let (heading, strip) = match list {
        List::Team => ("TEAM BATTLE RANKING", 1),
        List::Survival => ("SURVIVAL  RANKING", 2),
        List::Arcade => ("ARCADE RANKING", 4),
        _ => ("TIME  ATTACK  RANKING", 3),
    };
    // The head comes from above and the sign from the right, and they go that way.
    let out = (FADE as f32 - tick as f32).max(FADE as f32 * (1. - left)).max(0.);
    let (y, x) = (-2.4 * out, 20. * out);
    for (r, from) in [([0., 641.], [0., 640.]), ([-beyond, 0.], [0., 1.]), ([641., 641. + beyond], [639., 640.])] {
        b.picture([PICTURES, 1, strip], [r[0], y, r[1], y + 59.], [from[0], 0., from[1], 58.], C::WHITE)?;
    }
    super::menu::head(b, y)?;
    b.picture([PICTURES, 1, 0], [460. + x, 40., 637. + x, 105.], [0., 0., 176., 64.], C::WHITE)?;
    b.text(MIDDLE, 0, [320., 25. + y], 1., C::WHITE, heading);
    if super::hud::blinks(tick) {
        b.spaced(SMALL, 0, [320., 398.], "PRESS START");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runs_from_before_are_kept_and_each_fighter_has_one() {
        let old = br#"{"time_attack":[[616,"   "],[4294967295,""]],"survival":[[7,9,"   "],[7,4,"   "],[2,3,"   "],[0,0,""]]}"#;
        let r = serde_json::from_slice::<Records>(old).unwrap().renewed();
        assert_eq!((r.best(List::Standard, 0).unwrap().ticks, r.best(List::Standard, 1)), (616, None));
        assert_eq!([7, 2, 0].map(|f| r.best(List::Survival, f).map(|r| r.count)), [Some(9), Some(3), None]);
        let again = serde_json::from_slice::<Records>(&serde_json::to_vec(&r).unwrap()).unwrap().renewed();
        assert_eq!(again.best, r.best);
        let ranks: Vec<_> = r.ranking(List::Survival, |f| f != 13).into_iter().map(|r| r.0).collect();
        assert_eq!((&ranks[..3], ranks.len()), (&[7, 2, 14][..], 23));
    }
    #[test]
    fn a_run_counts_if_it_beats_the_fighters_best() {
        let mut r = Records::default().renewed();
        let run = |ticks, count| Run { ticks, count, name: String::new() };
        // Raphael leads with 20'07"65.
        assert!(!r.enter(List::Arcade, 13, run(72_459, 0)) && r.enter(List::Arcade, 13, run(72_458, 0)));
        r.sign(List::Arcade, 13, "AB");
        assert_eq!(r.ranking(List::Arcade, |_| true)[0], (13, Run { name: "AB".into(), ..run(72_458, 0) }));
        assert!(!r.enter(List::Survival, 13, run(1, 2)) && r.enter(List::Survival, 13, run(90_000, 4)) && r.enter(List::Survival, 13, run(80_000, 4)));
        assert_eq!([1, 2, 3, 4, 11, 12, 13, 21, 22].map(ordinal).join(" "), "1st 2nd 3rd 4th 11th 12th 13th 21st 22nd");
    }
    #[test]
    fn a_course_keeps_the_splits_of_its_fastest_run() {
        let mut r = Records::default();
        // As in the original: 2'30"00 a stage at first.
        assert_eq!(r.course(0, 8)[..2], [9000, 18_000]);
        r.finish(0, &[1, 2, 3, 4, 5, 6, 7, 72_459]);
        assert_eq!(r.course(0, 8)[7], 72_459);
        let run = [10, 20, 30, 40, 50, 60, 70, 80];
        r.finish(0, &run);
        r.finish(0, &[1, 2, 3, 4, 5, 6, 7, 81]);
        assert_eq!((r.course(0, 8), r.course(1, 8)[0]), (run.to_vec(), 9000));
    }
    #[test]
    fn the_ranking_comes_down_from_the_last_line_to_the_first() {
        // As measured in the original: the third line at 270 while the second is at 154, then 120, 220 and 320.
        let n = 15;
        let tick = (0..ranked(n)).find(|&t| place(1, n, t).0 >= 154.).unwrap();
        assert_eq!([1, 2, 3].map(|i| place(i, n, tick).0), [154., 270., 386.]);
        assert_eq!([0, 1, 2].map(|i| place(i, n, ranked(n) - REST).0), [120., 220., 320.]);
        assert_eq!((place(n - 1, n, 0), place(n - 2, n, 0).1 < 0.), ((TOP, 0.), true));
        assert_eq!([1, 2].map(|n| place(0, n, ranked(n)).0), [TOP; 2]);
    }
}
