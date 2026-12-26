//! Who is met where in the modes against the computer, by the US program's tables.
use super::series::Mode;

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
/// The record of an arena by its number.
fn record(arena: u16) -> usize {
    [0, 20, 34, 48, 62, 76, 90, 104, 118, 132, 146, 160][usize::from(arena)]
}
/// The life, of 1, a Survival win gives back; `left` of the round's time was left.
pub fn survival_heal(wins: u32, left: f32) -> f32 {
    let most = HEALS.get(wins as usize - 1).map_or(0., |&h| f32::from(h));
    most / 240. * if left > 0. { 0.7 + 0.3 * left } else { 0.6 }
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
}
#[derive(Clone, Debug)]
pub struct Route {
    mode: Mode,
    variant: usize,
    hero: u8,
    seed: u32,
    bout: u32,
    met: [bool; 33],
    seen: [bool; 12],
    teams: [bool; TEAMS.len()],
    /// Recent ones come again less probably.
    rests: [u8; 33],
    arenas: [u8; 11],
}
impl Route {
    pub fn new(mode: Mode, variant: usize, hero: u8, seed: u64) -> Self {
        // (two moments apart are far apart)
        let seed = (seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as u32;
        Self { mode, variant, hero, seed, bout: 0, met: [false; 33], seen: [false; 12], teams: [false; TEAMS.len()], rests: [0; 33], arenas: [0; 11] }
    }
    /// A first opponent chosen elsewhere.
    pub fn met(mut self, id: u8) -> Self {
        self.bout = 1;
        self.met[usize::from(id)] = true;
        self
    }
    pub fn stages(&self) -> u32 {
        match self.mode {
            Mode::TimeAttack => COURSES[self.variant].len() as u32,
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
            let open = destined(id).is_some() && id != self.hero && !RARE.contains(&id);
            if open && !(self.mode == Mode::Arcade && (self.met[usize::from(id)] || destined(self.hero) == Some(id))) && self.random(6) >= usize::from(self.rests[usize::from(id)]) {
                self.rests[usize::from(id)] = 10;
                return id;
            }
        }
    }
    fn anywhere(&mut self) -> u16 {
        self.arenas = self.arenas.map(|r| r.saturating_sub(1));
        loop {
            let arena = 1 + self.random(10);
            if self.random(5) >= usize::from(self.arenas[arena]) {
                self.arenas[arena] = 8;
                return arena as u16;
            }
        }
    }
    fn arcade(&mut self) -> (u8, u16) {
        let last = destined(self.hero);
        let (id, home) = match (self.bout, last) {
            (7, Some(id)) => return (id, 4),
            (8, _) => return (INFERNO, 11),
            (n, _) => {
                let open: Vec<u8> = ARCADE[(n as usize - 1).min(5)].iter().copied().filter(|&id| id != self.hero && Some(id) != last && !self.met[usize::from(id)]).collect();
                let id = if open.is_empty() { self.anybody() } else { open[self.random(open.len())] };
                (id, homes(id).into_iter().find(|&a| !self.seen[usize::from(a)]))
            }
        };
        self.met[usize::from(id)] = true;
        let arena = home.unwrap_or_else(|| loop {
            let arena = 1 + self.random(10);
            if arena != 4 && !self.seen[arena] {
                break arena as u16;
            }
        });
        self.seen[usize::from(arena)] = true;
        (id, arena)
    }
    /// The next match of the mode.
    pub fn meet(&mut self) -> Meeting {
        self.bout += 1;
        let n = self.bout as usize;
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
                let team = if n >= 5 {
                    LAST_TEAMS[self.random(LAST_TEAMS.len())]
                } else {
                    let open: Vec<usize> = (0..TEAMS.len()).filter(|&i| !self.teams[i]).collect();
                    let i = open[self.random(open.len())];
                    self.teams[i] = true;
                    TEAMS[i]
                };
                (team.to_vec(), Some(self.anywhere()))
            }
            _ => {
                let (id, arena) = self.arcade();
                (vec![id], Some(arena))
            }
        };
        Meeting { foes, stage: arena.map(record) }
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
                assert_eq!(all[6], Meeting { foes: vec![destined(hero).unwrap()], stage: Some(62) });
                assert_eq!(all[7], Meeting { foes: vec![INFERNO], stage: Some(160) });
            }
        }
        // Filmed: Talim begins against Xianghua at the windmill, among others.
        let first: Vec<Meeting> = (0..50).map(|seed| Route::new(Mode::Arcade, 0, 22, seed).meet()).collect();
        assert!(first.contains(&Meeting { foes: vec![13], stage: Some(34) }));
    }
    #[test]
    fn the_other_modes_follow_their_lists() {
        for (variant, stages) in [8, 8, 16].into_iter().enumerate() {
            let mut route = Route::new(Mode::TimeAttack, variant, 1, 0);
            assert_eq!(route.stages(), stages);
            assert_eq!((0..stages).map(|_| route.meet()).last().unwrap(), Meeting { foes: vec![INFERNO], stage: Some(160) });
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
    fn life_comes_back_by_the_time_left() {
        assert_eq!(survival_heal(1, 1.), 100. / 240.);
        assert_eq!(survival_heal(6, 0.), 78. / 240. * 0.6);
        assert_eq!(survival_heal(50, 1.), 0.);
        assert_eq!(team_heal(3, 0, 1.), 100. / 240.);
        assert_eq!(team_heal(8, 7, 0.), 150. / 240. * 0.4);
        assert_eq!(team_heal(2, 1, 1.), 150. / 240.);
    }
}
