//! Who is met where in the modes against the computer, by the US program's tables.
use super::{series::Mode, STAGES};
use anyhow::{Context, Result};
use ok_soulcalibur2_converter::pack::TABLES;
use std::{path::Path, sync::Arc};

/// The variants of a mode from here on are the Extra ones, fought with the weapons that were won.
pub const EXTRA: usize = 3;

const INFERNO: u8 = 19;
/// These come only where a table names them.
const RARE: [u8; 8] = [2, 6, INFERNO, 25, 28, 30, 31, 32];
/// Arcade's first six matches draw from these.
const ARCADE: [&[u8]; 6] = [&[22, 3, 13, 23], &[26, 12, 21, 17], &[5, 4, 20, 11, 18, 24], &[22, 3, 13, 23, 1, 15], &[5, 20, 4, 11, 18, 24], &[21, 17, 1, 15]];
/// Opponents and arenas of Time Attack's Standard, Alternative and Extreme.
const COURSES: [&[(u8, u16)]; 3] = [
    &[(22, 7), (3, 10), (13, 2), (1, 5), (11, 8), (23, 1), (12, 4), (INFERNO, 11)],
    &[(26, 10), (5, 6), (4, 2), (18, 3), (20, 9), (21, 8), (17, 4), (INFERNO, 11)],
    &[(12, 5), (11, 5), (23, 10), (15, 7), (5, 7), (4, 2), (18, 6), (26, 6), (1, 9), (13, 1), (21, 1), (3, 8), (20, 3), (17, 3), (22, 4), (INFERNO, 11)],
];
/// Team Battle: four of the first, then one of the last.
const TEAMS: [[u8; 3]; 16] = [
    [22, 23, 13],
    [18, 17, 20],
    [26, 12, 21],
    [12, 13, 4],
    [18, 17, 11],
    [23, 3, 11],
    [18, 5, 24],
    [15, 1, 3],
    [22, 26, 21],
    [15, 24, 20],
    [5, 22, 20],
    [26, 1, 4],
    [15, 5, 3],
    [4, 18, 1],
    [15, 1, 28],
    [21, 11, 28],
];
const LAST_TEAMS: [[u8; 3]; 4] = [[24, 25, INFERNO], [20, 25, INFERNO], [17, 25, INFERNO], [21, 28, INFERNO]];
/// Where Survival moves to another arena.
const MOVES: [(u32, u16); 11] = [(1, 6), (6, 3), (11, 2), (16, 9), (21, 1), (26, 5), (31, 7), (36, 8), (41, 10), (46, 4), (50, 11)];
/// How much of 240 a Survival win gives back at most.
const HEALS: [u8; 49] =
    [100, 100, 100, 92, 86, 78, 72, 64, 56, 48, 40, 32, 24, 24, 44, 18, 18, 18, 18, 80, 12, 12, 12, 12, 42, 8, 8, 8, 8, 80, 8, 8, 8, 8, 40, 8, 8, 8, 8, 60, 5, 5, 5, 5, 20, 5, 5, 5, 5];

/// The opponent of Arcade's seventh match.
fn destined(id: u8) -> Option<u8> {
    Some(match id {
        1 => 3,
        2 | 22 => 26,
        3 => 1,
        4 => 18,
        5 => 15,
        6 | 24 => 23,
        11 => 20,
        12 => 13,
        13 => 12,
        15 => 5,
        17 | 28 => 21,
        18 => 4,
        20 => 11,
        21 | INFERNO => 17,
        23 => 24,
        25 | 26 | 30..=32 => 22,
        _ => return None,
    })
}
/// The arenas an Arcade opponent prefers.
fn homes(id: u8) -> [u16; 4] {
    match id {
        1 => [5, 2, 7, 9],
        3 => [5, 3, 2, 9],
        4 => [7, 9, 2, 2],
        5 => [9, 6, 3, 8],
        11 => [8, 3, 6, 9],
        12 => [2, 6, 2, 7],
        13 => [2, 2, 7, 5],
        15 => [5, 2, 7, 9],
        17 => [6, 9, 3, 8],
        18 => [3, 6, 9, 2],
        20 => [9, 6, 8, 2],
        21 => [8, 9, 6, 7],
        22 => [2, 7, 6, 2],
        23 => [1, 2, 8, 7],
        24 => [6, 3, 9, 2],
        _ => [7, 2, 2, 5],
    }
}
/// The arena a fighter likes best.
pub fn home(id: u8) -> usize {
    record(homes(id)[0])
}
/// The record of an arena by its number, and its variant in the high byte.
fn record(arena: u16) -> usize {
    let first = [0, 20, 34, 48, 62, 76, 90, 104, 118, 132, 146, 160, 174, 194, 214, 246, 328][usize::from(arena & 255)];
    first + 7 * usize::from(arena >> 8)
}
/// The arenas that have to be unlocked, each with the variant that Stage Select shows first; only the Extra modes use them.
const HIDDEN: [u16; 5] = [12, 13, 0x10e, 0x70f, 0x710];

/// A row of Extra Survival: who comes (none: anybody), with which weapon, where, and how much of 240 the win gives back.
#[derive(Clone, Copy, Debug, Default)]
struct Trial {
    foe: Option<u8>,
    arms: u8,
    /// 0: the same arena again; none: any other.
    arena: Option<u16>,
    heal: u8,
}
/// The tables of the Extra modes, which are only in the program.
#[derive(Debug)]
pub struct Extra {
    arcade: Vec<Vec<u8>>,
    homes: Vec<[u16; 5]>,
    /// The opponent, the weapon and the arena.
    courses: [Vec<(u8, u8, u16)>; 3],
    trials: [Vec<Trial>; 3],
    teams: Vec<[u8; 3]>,
    last_teams: Vec<[u8; 3]>,
}
/// Of Extra Survival's rows, those that come again and again after the last.
const AGAIN: usize = 30;
impl Extra {
    /// None: the pack was made before these tables were kept.
    pub fn load(root: &Path) -> Option<Arc<Self>> {
        let data = kumite_fs::read(&root.join("tables.bin")).ok()?;
        Self::read(&data).map(Arc::new).map_err(|e| kumite_sdk::log(&format!("the Extra modes' tables: {e:#}"))).ok()
    }
    fn read(data: &[u8]) -> Result<Self> {
        let rows = |at: usize, size: usize, count: usize| -> Result<Vec<&[u8]>> {
            let from = at - TABLES.start;
            Ok(data.get(from..from + size * count).context("short tables")?.chunks(size).collect())
        };
        let half = |row: &[u8], i: usize| i16::from_le_bytes([row[2 * i], row[2 * i + 1]]);
        let fighter = |id: i16| u8::try_from(id).ok().filter(|&id| destined(id).is_some()).context("an unknown opponent");
        let arena = |v: u16| if v & 255 <= 16 && STAGES.contains(&record(v)) { Ok(v) } else { Err(anyhow::anyhow!("an unknown arena {v:#x}")) };
        let teams = |at: usize, most: usize| -> Result<Vec<[u8; 3]>> {
            let rows = rows(at, 8, most)?;
            rows.into_iter().take_while(|r| half(r, 0) >= 0).map(|r| Ok([fighter(half(r, 0))?, fighter(half(r, 1))?, fighter(half(r, 2))?])).collect()
        };
        let course = |at: usize, count: usize| -> Result<Vec<_>> { rows(at, 4, count)?.into_iter().map(|r| Ok((fighter(r[0].into())?, r[1], arena(u16::from_le_bytes([r[2], r[3]]))?))).collect() };
        let trial = |at: usize| -> Result<Vec<Trial>> {
            let row = |r: &[u8]| {
                Ok(Trial {
                    foe: (half(r, 0) >= 0).then(|| fighter(half(r, 0))).transpose()?,
                    arms: r[3],
                    arena: (half(r, 2) >= 0).then(|| arena(half(r, 2) as u16)).transpose()?,
                    heal: half(r, 3) as u8,
                })
            };
            rows(at, 8, 120)?.into_iter().map(row).collect()
        };
        let homes = |id: usize| -> Result<[u16; 5]> {
            let row = rows(0x3f_abb8 + 248 * id + 148, 10, 1)?[0];
            let places: [u16; 5] = std::array::from_fn(|i| half(row, i) as u16);
            places.iter().try_for_each(|&v| arena(v).map(|_| ()))?;
            Ok(places)
        };
        let this = Self {
            arcade: rows(0x3f_5e48, 9, 6)?.into_iter().map(|r| r.iter().copied().filter(|&id| id > 0).collect()).collect(),
            homes: (0..33).map(|id| if destined(id as u8).is_some() { homes(id) } else { Ok([1; 5]) }).collect::<Result<_>>()?,
            courses: [course(0x3f_6bf0, 8)?, course(0x3f_6c10, 8)?, course(0x3f_6c30, 20)?],
            // (behind an empty row each)
            trials: [trial(0x3f_6020)?, trial(0x3f_67b0)?, trial(0x3f_63e8)?],
            teams: teams(0x3f_6d60, 19)?,
            last_teams: teams(0x3f_6df8, 5)?,
        };
        anyhow::ensure!(this.arcade.iter().flatten().all(|&id| destined(id).is_some()) && !this.last_teams.is_empty() && this.teams.len() >= 4, "unexpected tables");
        Ok(this)
    }
}
/// What the player holds, which decides over the Extra modes' opponents and arenas.
#[derive(Clone, Debug, Default)]
pub struct Held {
    /// The weapons of each character number, a bit each.
    pub arms: Vec<u16>,
    /// The arenas of `HIDDEN`.
    pub arenas: [bool; 5],
}
/// The life, of 1, a Survival win gives back; `left` of the round's time was left.
pub fn survival_heal(wins: u32, left: f32) -> f32 {
    healed(HEALS.get(wins as usize - 1).map_or(0., |&h| f32::from(h)), left)
}
fn healed(most: f32, left: f32) -> f32 {
    most / 240. * if left > 0. { 0.7 + 0.3 * left } else { 0.6 }
}
/// The place in a fighter's list of the weapon the tables number from 1.
fn item(number: u8) -> u8 {
    if number < 2 {
        0
    } else {
        number
    }
}
/// The life, of 1, a winner in VS Team Battle gets back, by the team's size and its beaten members.
pub fn team_heal(size: usize, lost: usize, left: f32) -> f32 {
    let row = (lost + 8).saturating_sub(size).min(7);
    [50., 55., 60., 70., 80., 100., 125., 150.][row] / 240. * (0.4 + 0.6 * left)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    /// Character numbers in their order.
    pub foes: Vec<u8>,
    /// The arena's record; none: the same again.
    pub stage: Option<usize>,
    /// The weapon each bears.
    pub arms: Vec<u8>,
}
#[derive(Clone, Debug)]
pub struct Route {
    extra: Option<Arc<Extra>>,
    held: Held,
    mode: Mode,
    variant: usize,
    hero: u8,
    seed: u32,
    bout: u32,
    met: [bool; 33],
    seen: [bool; 17],
    teams: Vec<bool>,
    /// Recent ones come again less probably.
    rests: [u8; 33],
    arenas: [u8; 17],
}
impl Route {
    pub fn new(mode: Mode, variant: usize, hero: u8, seed: u64) -> Self {
        // (two moments apart are far apart)
        let seed = (seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as u32;
        Self { extra: None, held: Held::default(), mode, variant, hero, seed, bout: 0, met: [false; 33], seen: [false; 17], teams: vec![false; TEAMS.len()], rests: [0; 33], arenas: [0; 17] }
    }
    /// With the tables of the Extra modes and what the player holds.
    pub fn extra(mut self, extra: Arc<Extra>, held: Held) -> Self {
        self.teams = vec![false; extra.teams.len()];
        (self.extra, self.held) = (Some(extra), held);
        self
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// The life, of 1, a Survival win gives back; `left` of the round's time was left.
    pub fn heal(&self, wins: u32, left: f32) -> f32 {
        match &self.extra {
            Some(_) => healed(f32::from(self.trial(wins as usize).heal), left),
            None => survival_heal(wins, left),
        }
    }
    fn trial(&self, n: usize) -> Trial {
        let Some(extra) = &self.extra else { return Trial::default() };
        let rows = &extra.trials[self.variant - EXTRA];
        let i = n - 1;
        rows[if i < rows.len() { i } else { rows.len() - AGAIN + (i - rows.len()) % AGAIN }]
    }
    /// A weapon of a fighter's beside the first: the next two, or one the player holds.
    fn arms(&mut self, id: u8) -> u8 {
        if self.extra.is_none() {
            return 0;
        }
        let held = self.held.arms.get(usize::from(id)).copied().unwrap_or_default() | 0b1100;
        loop {
            let item = 1 + self.random(11) as u8;
            if item > 1 && held & (1 << item) != 0 {
                return item;
            }
        }
    }
    /// The arenas a match can be fought in, but Inferno's.
    fn open(&self) -> Vec<u16> {
        let hidden = HIDDEN.iter().zip(self.held.arenas).filter(|h| h.1 && self.extra.is_some()).map(|h| *h.0);
        (1..=10).chain(hidden).collect()
    }
    /// A first opponent chosen elsewhere.
    pub fn met(mut self, id: u8) -> Self {
        self.bout = 1;
        self.met[usize::from(id)] = true;
        self
    }
    pub fn stages(&self) -> u32 {
        match self.mode {
            Mode::TimeAttack => match &self.extra {
                Some(extra) => extra.courses[self.variant - EXTRA].len() as u32,
                None => COURSES[self.variant].len() as u32,
            },
            // (without an end)
            Mode::Survival if self.extra.is_some() => u32::MAX,
            Mode::Survival => 50,
            Mode::Team => 5,
            _ => 8,
        }
    }
    fn random(&mut self, n: usize) -> usize {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(self.seed) * n as u64) >> 32) as usize
    }
    fn anybody(&mut self) -> u8 {
        self.rests = self.rests.map(|r| r.saturating_sub(1));
        loop {
            let id = self.random(33) as u8;
            // (a number without a fighter has no destined opponent)
            let rare: &[u8] = match (self.mode, &self.extra) {
                (Mode::Arcade, Some(_)) => &[INFERNO],
                (Mode::Survival, Some(_)) => &[INFERNO, 25, 28],
                _ => &RARE,
            };
            let open = destined(id).is_some() && id != self.hero && !rare.contains(&id);
            if open && !(self.mode == Mode::Arcade && (self.met[usize::from(id)] || destined(self.hero) == Some(id))) && self.random(6) >= usize::from(self.rests[usize::from(id)]) {
                self.rests[usize::from(id)] = 10;
                return id;
            }
        }
    }
    fn anywhere(&mut self) -> u16 {
        self.arenas = self.arenas.map(|r| r.saturating_sub(1));
        let open = self.open();
        loop {
            let arena = open[self.random(open.len())];
            let i = usize::from(arena & 255);
            if self.random(5) >= usize::from(self.arenas[i]) {
                self.arenas[i] = 8;
                return arena;
            }
        }
    }
    fn arcade(&mut self) -> (u8, u16) {
        let last = destined(self.hero);
        let extra = self.extra.clone();
        let seen = |this: &Self, arena: u16| this.seen[usize::from(arena & 255)];
        let (id, home) = match (self.bout, last) {
            (7, Some(id)) => return (id, 4),
            (8, _) => return (INFERNO, 11),
            (n, _) => {
                let group = (n as usize - 1).min(5);
                let group = extra.as_ref().map_or(ARCADE[group], |e| &e.arcade[group]);
                let open: Vec<u8> = group.iter().copied().filter(|&id| id != self.hero && Some(id) != last && !self.met[usize::from(id)]).collect();
                let id = if open.is_empty() { self.anybody() } else { open[self.random(open.len())] };
                let homes = extra.map_or(homes(id).to_vec(), |e| e.homes[usize::from(id)].to_vec());
                let known = |a: u16| a & 255 < 12 || self.held.arenas[usize::from(a & 255) - 12];
                (id, homes.into_iter().find(|&a| known(a) && !seen(self, a)))
            }
        };
        self.met[usize::from(id)] = true;
        let arena = home.unwrap_or_else(|| {
            let open: Vec<u16> = self.open().into_iter().filter(|&a| a != 4 && !seen(self, a)).collect();
            open[self.random(open.len())]
        });
        self.seen[usize::from(arena & 255)] = true;
        (id, arena)
    }
    /// The next match of the mode.
    pub fn meet(&mut self) -> Meeting {
        self.bout += 1;
        let n = self.bout as usize;
        let extra = self.extra.clone();
        if let Some(extra) = &extra {
            match self.mode {
                Mode::TimeAttack => {
                    let course = &extra.courses[self.variant - EXTRA];
                    let (id, arms, arena) = course[(n - 1).min(course.len() - 1)];
                    return Meeting { foes: vec![id], stage: Some(record(arena)), arms: vec![item(arms)] };
                }
                Mode::Survival => {
                    let row = self.trial(n);
                    let id = row.foe.unwrap_or_else(|| self.anybody());
                    let arena = row.arena.unwrap_or_else(|| self.anywhere());
                    return Meeting { foes: vec![id], stage: (arena > 0).then(|| record(arena)), arms: vec![item(row.arms)] };
                }
                _ => {}
            }
        }
        let (foes, arena) = match self.mode {
            Mode::TimeAttack => {
                let course = COURSES[self.variant];
                let (id, arena) = course[(n - 1).min(course.len() - 1)];
                (vec![id], Some(arena))
            }
            Mode::Survival => {
                let id = if n == 50 { INFERNO } else { self.anybody() };
                (vec![id], MOVES.iter().find(|m| m.0 == self.bout).map(|m| m.1))
            }
            Mode::Team => {
                let (teams, last) = extra.as_ref().map_or((&TEAMS[..], &LAST_TEAMS[..]), |e| (&e.teams, &e.last_teams));
                let team = if n >= 5 {
                    last[self.random(last.len())]
                } else {
                    let open: Vec<usize> = (0..teams.len()).filter(|&i| !self.teams[i]).collect();
                    let i = open[self.random(open.len())];
                    self.teams[i] = true;
                    teams[i]
                };
                (team.to_vec(), Some(self.anywhere()))
            }
            _ => {
                let (id, arena) = self.arcade();
                (vec![id], Some(arena))
            }
        };
        let arms = foes.iter().map(|&id| self.arms(id)).collect();
        Meeting { foes, stage: arena.map(record), arms }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ok_soulcalibur2_converter::FIGHTER_IDS;
    #[test]
    fn arcade_meets_each_once_and_ends_in_the_chapel_and_with_inferno() {
        for hero in FIGHTER_IDS {
            for seed in 0..50 {
                let mut route = Route::new(Mode::Arcade, 0, hero, seed);
                let all: Vec<Meeting> = (0..8).map(|_| route.meet()).collect();
                for (i, m) in all[..7].iter().enumerate() {
                    assert!(m.foes[0] != hero && all[..i].iter().all(|o| o.foes != m.foes && o.stage != m.stage), "{hero} {seed}: {all:?}");
                }
                assert_eq!(all[6], Meeting { foes: vec![destined(hero).unwrap()], stage: Some(62), arms: vec![0] });
                assert_eq!(all[7], Meeting { foes: vec![INFERNO], stage: Some(160), arms: vec![0] });
            }
        }
        // Filmed: Talim begins against Xianghua at the windmill, among others.
        let first: Vec<Meeting> = (0..50).map(|seed| Route::new(Mode::Arcade, 0, 22, seed).meet()).collect();
        assert!(first.contains(&Meeting { foes: vec![13], stage: Some(34), arms: vec![0] }));
    }
    #[test]
    fn the_other_modes_follow_their_lists() {
        for (variant, stages) in [8, 8, 16].into_iter().enumerate() {
            let mut route = Route::new(Mode::TimeAttack, variant, 1, 0);
            assert_eq!(route.stages(), stages);
            assert_eq!((0..stages).map(|_| route.meet()).last().unwrap(), Meeting { foes: vec![INFERNO], stage: Some(160), arms: vec![0] });
        }
        let mut route = Route::new(Mode::Survival, 0, 1, 7);
        let all: Vec<Meeting> = (0..50).map(|_| route.meet()).collect();
        assert!(all[..49].windows(4).all(|w| w[1..].iter().all(|m| m.foes != w[0].foes)));
        assert_eq!((all[0].stage, all[1].stage, all[5].stage), (Some(90), None, Some(48)));
        assert_eq!(all[49].foes, [INFERNO]);
        let mut route = Route::new(Mode::Team, 0, 1, 7);
        let all: Vec<Meeting> = (0..5).map(|_| route.meet()).collect();
        assert!(all[4].foes[2] == INFERNO && all.windows(2).all(|w| w[0] != w[1]));
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn the_extra_modes_follow_the_programs_tables() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").context("set OK_SC2")?);
        let extra = Extra::load(&root).context("no tables")?;
        let route = |mode, variant, seed, held: Held| Route::new(mode, EXTRA + variant, 22, seed).extra(extra.clone(), held);
        // Filmed: Talim meets Cervantes at arena 10 in Standard, and Inferno ends each course.
        for (variant, first, stages) in [(0, (26, 146, 2), 8), (1, (22, 104, 3), 8), (2, (12, 76, 2), 20)] {
            let mut r = route(Mode::TimeAttack, variant, 0, Held::default());
            assert_eq!(r.stages(), stages);
            let all: Vec<Meeting> = (0..stages).map(|_| r.meet()).collect();
            assert_eq!(all[0], Meeting { foes: vec![first.0], stage: Some(first.1), arms: vec![first.2] });
            assert_eq!((all.last().unwrap().foes[0], all.last().unwrap().stage), (INFERNO, Some(160)));
        }
        for variant in 0..3 {
            let mut r = route(Mode::Survival, variant, 5, Held::default());
            let all: Vec<Meeting> = (0..200).map(|_| r.meet()).collect();
            assert_eq!([10, 20, 30, 120, 150, 180].map(|n| all[n - 1].foes[0]), [28, 25, INFERNO, INFERNO, INFERNO, INFERNO]);
            assert!(all[0].stage.is_some() && all[1].stage.is_none());
            assert_eq!(r.heal(1, 1.), if variant == 0 { 220. / 240. } else { 0. });
        }
        // Weapons and arenas the player does not hold do not come.
        let all = |held: Held| -> Vec<Meeting> {
            (0..200)
                .flat_map(|seed| {
                    let mut r = route(Mode::Arcade, 0, seed, held.clone());
                    (0..8).map(move |_| r.meet()).collect::<Vec<_>>()
                })
                .collect()
        };
        let few = all(Held::default());
        assert!(few.iter().all(|m| matches!(m.arms[0], 2 | 3) && m.stage.unwrap() <= 160));
        let many = all(Held { arms: vec![0xffc; 33], arenas: [true; 5] });
        assert!((2..12).all(|item| many.iter().any(|m| m.arms[0] == item)));
        assert!([181, 194, 221, 377].iter().all(|&s| many.iter().any(|m| m.stage == Some(s))));
        let mut r = route(Mode::Team, 0, 3, Held::default());
        let all: Vec<Meeting> = (0..5).map(|_| r.meet()).collect();
        assert!(all[4].foes[2] == INFERNO && all.iter().all(|m| m.arms.len() == 3));
        Ok(())
    }
    #[test]
    fn life_comes_back_by_the_time_left() {
        assert_eq!(survival_heal(1, 1.), 100. / 240.);
        assert_eq!(survival_heal(6, 0.), 78. / 240. * 0.6);
        assert_eq!(survival_heal(50, 1.), 0.);
        assert_eq!(team_heal(3, 0, 1.), 100. / 240.);
        assert_eq!(team_heal(8, 7, 0.), 150. / 240. * 0.4);
        assert_eq!(team_heal(2, 1, 1.), 150. / 240.);
    }
}
