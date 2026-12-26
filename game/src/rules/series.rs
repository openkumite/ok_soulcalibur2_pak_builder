//! Rules for local ladders and elimination teams. The bout owns rounds
//! and damage, while this module decides who enters the next bout.
use super::{
    route::{team_heal, Route},
    LIFE,
};
use ok_soulcalibur2_converter::FIGHTER_IDS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Arcade,
    Versus,
    TimeAttack,
    Survival,
    Team,
    VersusTeam,
    Practice,
    WeaponMaster,
    Watch,
}
impl Mode {
    pub const ALL: [Self; 9] = [Self::Arcade, Self::Versus, Self::TimeAttack, Self::Survival, Self::Team, Self::VersusTeam, Self::Practice, Self::WeaponMaster, Self::Watch];
    pub fn team(self) -> bool {
        matches!(self, Self::Team | Self::VersusTeam)
    }
    pub fn versus(self) -> bool {
        matches!(self, Self::Versus | Self::VersusTeam)
    }
    pub fn single(self) -> bool {
        matches!(self, Self::Arcade | Self::TimeAttack | Self::Survival | Self::Team | Self::WeaponMaster)
    }
    pub fn one_round(self) -> bool {
        self.team() || self == Self::Survival
    }
    pub fn timed(self) -> bool {
        matches!(self, Self::Survival | Self::TimeAttack)
    }
    pub fn max_team(self) -> usize {
        if self == Self::VersusTeam {
            8
        } else {
            3
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Arcade => "ARCADE",
            Self::Versus => "VERSUS",
            Self::Practice => "PRACTICE",
            Self::Watch => "WATCH",
            Self::WeaponMaster => "WEAPON MASTER",
            Self::TimeAttack => "TIME ATTACK",
            Self::Survival => "SURVIVAL",
            Self::Team => "TEAM BATTLE",
            Self::VersusTeam => "VS TEAM BATTLE",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    pub fighter: usize,
    pub outfit: usize,
    /// The weapon's place in the fighter's list.
    pub arms: usize,
}
#[derive(Clone, Debug)]
pub struct Series {
    pub mode: Mode,
    pub teams: [Vec<Pick>; 2],
    pub current: [usize; 2],
    pub life: [i32; 2],
    pub elapsed: u32,
    pub cleared: u32,
    pub finished: Option<usize>,
    /// How many opponents there are.
    pub stages: u32,
    /// The arena's record, where the mode decides.
    pub stage: Option<usize>,
    /// The ticks each stage of Time Attack ended at, and the record's.
    pub splits: Vec<u32>,
    pub rival: Vec<u32>,
    /// Survival's beaten fighters.
    pub beaten: Vec<usize>,
    route: Option<Route>,
}
impl Default for Series {
    fn default() -> Self {
        Self {
            mode: Mode::Arcade,
            teams: Default::default(),
            current: [0; 2],
            life: [LIFE; 2],
            elapsed: 0,
            cleared: 0,
            finished: None,
            stages: 8,
            stage: None,
            splits: Vec::new(),
            rival: Vec::new(),
            beaten: Vec::new(),
            route: None,
        }
    }
}
impl Series {
    /// Whether a team still wants this fighter.
    pub fn free(&self, seat: usize, fighter: usize) -> bool {
        self.teams[seat].iter().all(|p| p.fighter != fighter)
    }
    pub fn push(&mut self, seat: usize, pick: Pick, limit: usize) -> bool {
        let Some(team) = self.teams.get_mut(seat) else {
            return false;
        };
        if team.len() >= limit || team.iter().any(|p| p.fighter == pick.fighter) {
            return false;
        }
        team.push(pick);
        true
    }
    /// The first opponents of a mode against the computer.
    pub fn enter(&mut self, hero: Pick, route: Route) {
        if self.teams[0].is_empty() {
            self.teams[0].push(hero);
        }
        self.route = Some(route);
        self.next_opposition();
    }
    /// `route`: for a mode against the computer that was not entered, its opponents after the first.
    pub fn begin(&mut self, mode: Mode, route: Option<Route>, opening: [Pick; 2], count: usize, size: usize) {
        let mut teams = std::mem::take(&mut self.teams);
        for (id, team) in teams.iter_mut().enumerate() {
            if !mode.team() {
                team.clear();
            }
            if team.is_empty() {
                team.push(opening[id]);
                if mode.team() {
                    for i in 1..size.min(mode.max_team()).min(count) {
                        team.push(Pick { fighter: (opening[id].fighter + i) % count, ..Pick::default() });
                    }
                }
            }
        }
        let number = |p: Pick| FIGHTER_IDS.get(p.fighter).copied().unwrap_or_default();
        let route = self.route.take().or_else(|| route.map(|r| r.met(number(opening[1])))).filter(|_| mode.single());
        *self = Self { mode, teams, stages: route.as_ref().map_or(8, Route::stages), route, ..Self::default() };
    }
    pub fn entrants(&self) -> Option<[Pick; 2]> {
        Some([*self.teams[0].get(self.current[0])?, *self.teams[1].get(self.current[1])?])
    }
    pub fn remaining(&self, i: usize) -> usize {
        self.teams[i].len().saturating_sub(self.current[i])
    }
    fn next_opposition(&mut self) {
        let Some(meeting) = self.route.as_mut().map(Route::meet) else {
            return;
        };
        self.stage = meeting.stage;
        // The same fighter on both sides has the other costume.
        let outfit = |fighter| usize::from(self.teams[0].iter().any(|p| (p.fighter, p.outfit) == (fighter, 0)));
        let foes = meeting.foes.iter().zip(meeting.arms);
        self.teams[1] =
            foes.filter_map(|(id, arms)| Some((FIGHTER_IDS.iter().position(|f| f == id)?, arms))).map(|(fighter, arms)| Pick { fighter, outfit: outfit(fighter), arms: arms.into() }).collect();
    }
    /// Returns true when the next bout should load. A draw is settled
    /// in the same bout by the normal round reset.
    /// `left` is the part of the round's time that was left.
    pub fn advance(&mut self, winner: usize, health: i32, left: f32) -> bool {
        if self.finished.is_some() || winner > 1 || self.entrants().is_none() {
            return false;
        }
        let loser = 1 - winner;
        if self.mode.team() {
            self.current[loser] += 1;
            if self.remaining(loser) > 0 {
                let heal = if self.mode == Mode::VersusTeam { team_heal(self.teams[winner].len(), self.current[winner], left) } else { 0. };
                self.life[winner] = (health + (heal * LIFE as f32) as i32).clamp(1, LIFE);
                self.life[loser] = LIFE;
                return true;
            }
        }
        if self.mode.single() && winner == 0 {
            self.cleared = self.cleared.saturating_add(1);
            if self.cleared < self.stages {
                self.life = [LIFE; 2];
                if self.mode == Mode::Survival {
                    let heal = self.route.as_ref().map_or(0., |r| r.heal(self.cleared, left));
                    self.life[0] = (health + (heal * LIFE as f32) as i32).clamp(1, LIFE);
                }
                self.current = [0; 2];
                self.next_opposition();
                return true;
            }
        }
        self.finished = Some(winner);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn begin(mode: Mode) -> Series {
        let mut s = Series::default();
        s.begin(mode, Some(Route::new(mode, 0, FIGHTER_IDS[0], 0)), [Pick::default(), Pick { fighter: 5, outfit: 1, arms: 0 }], 24, 3);
        s
    }
    #[test]
    fn a_team_keeps_its_survivor_until_eliminated() {
        let mut s = begin(Mode::VersusTeam);
        assert!(s.advance(0, 71, 0.));
        assert_eq!(s.life, [71 + 40, LIFE]);
        assert_eq!(s.entrants().unwrap()[1].fighter, 6);
        assert!(s.advance(1, 48, 0.));
        assert_eq!(s.life, [LIFE, 48 + 50]);
        assert_eq!(s.current, [1, 1]);
        assert!(s.advance(0, 30, 1.));
        assert!(!s.advance(0, 11, 1.));
        assert_eq!(s.finished, Some(0));
        assert_eq!(s.remaining(1), 0);
        assert_eq!(s.entrants(), None);
    }
    #[test]
    fn completed_ladder_cannot_be_counted_twice() {
        for mode in [Mode::TimeAttack, Mode::Arcade, Mode::Team] {
            let mut s = begin(mode);
            let wins = if mode == Mode::Team { 15 } else { 8 };
            for _ in 1..wins {
                assert!(s.advance(0, 18, 1.));
            }
            assert!(!s.advance(0, 18, 1.));
            assert!(!s.advance(0, 18, 1.));
            assert_eq!(s.cleared, s.stages);
        }
    }
    #[test]
    fn a_course_with_the_same_fighter_has_the_other_costume() {
        let talim = FIGHTER_IDS.iter().position(|&id| id == 22).unwrap();
        let mut s = Series::default();
        s.enter(Pick { fighter: talim, ..Pick::default() }, Route::new(Mode::TimeAttack, 0, 22, 0));
        assert_eq!(s.teams[1], [Pick { fighter: talim, outfit: 1, arms: 0 }]);
    }
    #[test]
    fn survival_gives_back_some_life() {
        let mut s = begin(Mode::Survival);
        assert!(s.advance(0, 17, 1.));
        assert_eq!(s.life, [17 + 100, LIFE]);
        assert!(s.advance(0, LIFE, 1.));
        assert_eq!(s.life[0], LIFE);
        assert!(!s.advance(1, 48, 1.));
        assert_eq!((s.cleared, s.stages), (2, 50));
    }
    #[test]
    fn lineups_are_independent_and_preserve_outfits() {
        let mut s = Series::default();
        let p = Pick { fighter: 2, outfit: 1, arms: 0 };
        for i in 0..2 {
            assert!(s.push(i, p, 2));
            assert!(!s.push(i, Pick { outfit: 0, ..p }, 2));
            assert!(s.push(i, Pick::default(), 2));
            assert!(!s.push(i, Pick { fighter: 3, ..p }, 2));
        }
        s.begin(Mode::VersusTeam, None, [Pick::default(); 2], 24, 2);
        assert_eq!(s.entrants(), Some([p; 2]));
    }
}
