//! The first mission: a teacher who asks for one exercise after the other.
use super::super::{Action, Actor, Fight, Pad};

/// Its texts, by their places in the mission texts.
pub const FIRST: usize = 64;
pub const LAST: usize = 87;
/// What is asked and what is said once it is done. (the ways of running and of the Guard Impact are told by the pad's name;
/// these are the PS2's)
const EXERCISES: [(usize, usize); 9] = [(64, 65), (66, 67), (68, 69), (70, 71), (72, 75), (76, 77), (78, 79), (82, 83), (84, 85)];
const PRAISE: usize = 86;
/// The ticks he speaks while the clock stands. (measured on a slowed machine, about four seconds)
pub const TALK: usize = 240;
/// The ticks to run about.
const RUN: usize = 90;

#[derive(Clone, Copy, PartialEq)]
enum Turn {
    /// He asks, and the player tries.
    Ask,
    Reply,
    Praise,
    Passed,
}
#[derive(Clone, Copy)]
pub struct Lesson {
    exercise: usize,
    turn: Turn,
    /// The ticks he still speaks.
    talk: usize,
    /// The attack button pressed last.
    pressed: u8,
    done: usize,
}
impl Default for Lesson {
    fn default() -> Self {
        Self { exercise: 0, turn: Turn::Ask, talk: TALK, pressed: 0, done: 0 }
    }
}
impl Lesson {
    pub fn exercise(&self) -> usize {
        self.exercise
    }
    pub fn passed(&self) -> bool {
        self.turn == Turn::Passed
    }
    pub fn talks(&self) -> bool {
        self.talk > 0
    }
    /// What is read now, as a place among the lesson's texts.
    pub fn text(&self, lost: bool) -> usize {
        let (ask, reply) = EXERCISES[self.exercise];
        let text = match self.turn {
            _ if lost => LAST,
            Turn::Ask => ask,
            Turn::Reply => reply,
            Turn::Praise | Turn::Passed => PRAISE,
        };
        text - FIRST
    }
    pub fn skip(&mut self) {
        self.talk = self.talk.min(1);
    }
    /// A tick of his speech, while all stand still. True: he spoke.
    pub fn speak(&mut self) -> bool {
        if self.talk == 0 {
            return false;
        }
        self.talk -= 1;
        if self.talk == 0 {
            self.turn = match self.turn {
                Turn::Reply if self.exercise + 1 == EXERCISES.len() => Turn::Praise,
                Turn::Reply => {
                    self.exercise += 1;
                    (self.pressed, self.done) = (0, 0);
                    Turn::Ask
                }
                Turn::Praise => Turn::Passed,
                turn => return turn == Turn::Ask,
            };
            if self.turn != Turn::Passed {
                self.talk = TALK;
            }
        }
        true
    }
    /// The teacher's pad.
    pub(super) fn before(&mut self, f: &Fight, player: Pad) -> Pad {
        let pressed = player.buttons & 7;
        if pressed.is_power_of_two() {
            self.pressed = pressed;
        }
        let [me, you] = [&f.actors[1], &f.actors[0]];
        let forward = f.facing_sign() < 0.;
        let toward = Pad { right: forward, left: !forward, ..Default::default() };
        match self.exercise {
            3 | 7 if me.position.distance(you.position) > 1.7 => toward,
            3 | 7 => Pad { buttons: if f.time % 100 < 3 { 1 + (f.time / 100 % 2) as u8 } else { 0 }, ..Default::default() },
            // he shows the Guard Impact
            6 if matches!(you.action, Action::Strike(id) if you.frame + 5 == you.style.strikes[id].start) => Pad { buttons: 8, ..toward },
            _ => Pad::default(),
        }
    }
    pub(super) fn after(&mut self, f: &Fight) {
        if self.turn != Turn::Ask || self.talk > 0 {
            return;
        }
        // (the blows are kept by who takes them)
        let [his, mine] = [&f.impacts[0], &f.impacts[1]].map(|hit| hit.as_ref().filter(|h| h.age == 0));
        let struck = mine.is_some_and(|h| !h.guarded && !h.deflected);
        let [me, you] = &f.actors;
        // (blades that clash and attacks that turn a blow away are no Guard Impact)
        let impact = |p: &Actor| matches!(p.action, Action::Repelled | Action::Parried);
        let done = match self.exercise {
            0..=2 => struck && self.pressed == 1 << self.exercise,
            3 => his.is_some_and(|h| h.guarded && !h.deflected),
            4 => {
                self.done += usize::from(matches!(me.action, Action::Step(_) | Action::Advance | Action::Retreat));
                self.done >= RUN
            }
            5 => me.action == Action::Throwing,
            6 => mine.is_some_and(|h| h.deflected) && impact(you),
            7 => his.is_some_and(|h| h.deflected) && impact(me),
            _ => me.action == Action::Charge,
        };
        if done {
            (self.turn, self.talk) = (Turn::Reply, TALK);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires OK_SC2"]
    fn only_a_guard_or_an_impact_of_ones_own_passes_its_lesson() -> anyhow::Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let asks = |exercise| Lesson { exercise, talk: 0, ..Lesson::default() };
        let passes = |f: &Fight, exercise| {
            let mut lesson = asks(exercise);
            lesson.after(f);
            lesson.turn == Turn::Reply
        };
        let mut f = Fight::on_stage(&root, [0, 0], 20)?;
        let id = f.actors[0].style.strikes.iter().position(|s| s.damage > 0).unwrap();
        for p in &mut f.actors {
            p.set(Action::Strike(id));
        }
        f.throw_off(glam::Vec3::ZERO, glam::Vec3::X);
        assert_eq!([3, 6, 7].map(|e| passes(&f, e)), [false; 3], "a clash");

        // the teacher's own blows, met with a Guard Impact and with a guard
        for (buttons, forward, passed) in [(8, true, 7), (8, false, 3)] {
            f.reset();
            for (p, x) in f.actors.iter_mut().zip([-0.6, 0.6]) {
                p.position.x = x;
            }
            let mut seen = [false; 2];
            let start = f.actors[1].style.strikes[id].start;
            for t in 0..start + 12 {
                let late = t + 5 >= start;
                let pad = Pad { buttons: if late || !forward { buttons } else { 0 }, right: forward && late, ..Default::default() };
                f.step([pad, Pad { buttons: u8::from(t == 0), ..Default::default() }]);
                for (s, e) in seen.iter_mut().zip([3, 7]) {
                    *s |= passes(&f, e);
                }
            }
            assert_eq!(seen, [passed == 3, passed == 7], "{passed}");
        }
        Ok(())
    }
}
