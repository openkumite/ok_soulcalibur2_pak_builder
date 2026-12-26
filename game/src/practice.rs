//! Practice: what the opponent does, the combo's damage, and a move of the command list shown.
use crate::rules::{data::Level, practice::Technique, Action, Fight};
use ok_pak_common::input::Pad;
use std::collections::VecDeque;

/// Something the opponent can be set to: its name and help, and the ways of it with theirs.
pub(super) struct Drill {
    pub name: &'static str,
    pub help: &'static str,
    pub ways: &'static [(&'static str, &'static str)],
}
const GUARDS: &[(&str, &str)] = &[
    ("NORMAL", "NORMAL: Will not guard attacks."),
    ("GUARD", "GUARD: Will guard attacks."),
    ("GUARD ALL", "GUARD ALL: Will guard all attacks."),
    ("GUARD 2ND ATTACK", "GUARD 2ND ATTACK: Will guard from the\nsecond attack."),
];
pub(super) const DRILLS: [Drill; 8] = [
    Drill { name: "STAND", help: "Set opponent in standing position.", ways: GUARDS },
    Drill { name: "CROUCH", help: "Set opponent in crouching position.", ways: GUARDS },
    Drill {
        name: "DOWN",
        help: "Set opponent in downed position.",
        ways: &[("FACE UP", "FACE UP: Will stay down on the ground facing\nup."), ("FACE DOWN", "FACE DOWN: Will stay down on the ground facing\ndown.")],
    },
    Drill {
        name: "JUMP",
        help: "Make the opponent jump.",
        ways: &[("UP", "UP: Will continuously jump straight up."), ("FORWARD", "FORWARD: Will continuously jump forward."), ("BACKWARD", "BACKWARD: Will continuously jump backward.")],
    },
    Drill {
        name: "8-WAY RUN",
        help: "Make the opponent run.",
        ways: &[
            ("RUN RIGHT", "RUN RIGHT: Will continuously run to their right."),
            ("RUN LEFT", "RUN LEFT: Will continuously run to their left."),
            ("RUN RANDOMLY", "RUN RANDOMLY: Will continuously run in\nrandom directions."),
            ("STEP RIGHT", "STEP RIGHT: Will continuously sidestep to their\nright."),
            ("STEP LEFT", "STEP LEFT: Will continuously sidestep to their\nleft."),
        ],
    },
    Drill {
        name: "ATTACK",
        help: "Make the opponent attack.",
        ways: &[
            ("A-ATTACK", "A-ATTACK: Will continuously use Horizontal\nAttacks."),
            ("B-ATTACK", "B-ATTACK: Will continuously use Vertical\nAttacks."),
            ("KICK", "KICK: Will continuously use Kicks."),
            ("THROW", "THROW: Will continuously use Throws."),
        ],
    },
    Drill {
        name: "GUARD IMPACT",
        help: "Make the opponent Guard Impact.",
        ways: &[("NORMAL", "NORMAL: Will Guard Impact attacks."), ("ATTACK", "ATTACK: Will Counterattack after Guard\nImpacting attacks.")],
    },
    Drill {
        name: "CONTROLLER",
        help: "Set the controller that controls the opponent.",
        ways: &[("1P", "Use the 1P controller to control the\nopponent."), ("2P", "Use the 2P controller to control the\nopponent.")],
    },
];

/// Practice Options, by the place in each row's values.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Setup {
    /// Against the computer, not a drill.
    pub cpu: bool,
    /// The drill and its way.
    pub drill: (usize, usize),
    pub level: usize,
    pub counter: bool,
    /// How much is shown: nothing, a little, all.
    pub info: usize,
}
impl Default for Setup {
    fn default() -> Self {
        Self { cpu: false, drill: (0, 0), level: 1, counter: false, info: 2 }
    }
}
/// A move of the command list played over and over, and the list it was chosen in.
pub(super) struct Show {
    pub list: super::pause::Pause,
    pub at: (usize, usize),
    /// Its name and buttons are on the screen.
    pub data: bool,
    rest: usize,
}

const GUARD: u8 = 8;
/// The ticks between two showings.
const REST: usize = 60;
/// How long the opponent guards after the first hit.
const WARY: u8 = 90;

#[derive(Default)]
pub(super) struct Training {
    pub setup: Setup,
    pub show: Option<Show>,
    playback: VecDeque<Pad>,
    crouch_demo: bool,
    /// The combo so far, none between two, and what the last one came to.
    pub combo: Option<i32>,
    pub last: Option<i32>,
    wary: u8,
    riposte: bool,
    tick: usize,
}
impl Training {
    /// A new fight with the same options.
    pub fn new(setup: Setup) -> Self {
        Self { setup, ..Self::default() }
    }
    pub fn reset(&mut self, fight: &mut Fight) {
        fight.reset();
        *self = Self { setup: self.setup, show: self.show.take(), ..Self::default() };
    }
    /// The shown move from its beginning.
    fn play(&mut self, fight: &mut Fight) {
        let Some(at) = self.show.as_ref().map(|s| s.at) else { return };
        let style = fight.actors[0].style.clone();
        let Some(entry) = style.guide.get(at.0).and_then(|rows| rows.get(at.1)) else { return };
        self.reset(fight);
        self.begin(entry, fight);
    }
    fn begin(&mut self, entry: &Technique, fight: &mut Fight) {
        if entry.position(fight).is_ok() {
            self.playback = entry.inputs.clone().into();
            self.crouch_demo = entry.needs_crouching_dummy() && self.setup == Setup::default();
        }
    }
    pub fn show(&mut self, list: super::pause::Pause, at: (usize, usize), fight: &mut Fight) {
        self.show = Some(Show { list, at, data: true, rest: 0 });
        self.play(fight);
    }
    /// No move is shown any more: the list to go back to.
    pub fn hide(&mut self) -> Option<super::pause::Pause> {
        self.playback.clear();
        self.crouch_demo = false;
        self.show.take().map(|s| s.list)
    }
    pub fn inputs(&mut self, f: &mut Fight, pads: &mut [Pad; 2]) {
        if let Some(show) = &mut self.show {
            pads[0] = Pad::default();
            if self.playback.is_empty() && f.actors[0].action.free() {
                show.rest += 1;
                if show.rest > REST {
                    self.play(f);
                }
            } else {
                show.rest = 0;
            }
        }
        // Supply the low target through ordinary inputs. A live P2 input always takes precedence.
        if self.crouch_demo {
            self.crouch_demo = pads[1] == Pad::default() && (!self.playback.is_empty() || matches!(f.actors[0].action, Action::Reach(_)));
            if self.crouch_demo {
                pads[1] = Pad { down: true, buttons: GUARD, ..Default::default() };
            }
        }
        if let Some(pad) = self.playback.pop_front() {
            pads[0] = pad;
        }
        self.tick += 1;
        self.wary = self.wary.saturating_sub(1);
        f.counter = self.setup.counter;
        f.open = false;
        if self.setup.cpu {
            pads[1] = f.cpu(1);
        } else if !self.crouch_demo {
            self.drill(f, pads);
        }
    }
    fn drill(&mut self, f: &mut Fight, pads: &mut [Pad; 2]) {
        let idle = Pad::default();
        let (me, foe) = (&f.actors[1], &f.actors[0]);
        // The opponent goes forward to the right of the screen.
        let right = f.facing_sign() < 0.;
        let forward = |on: bool| Pad { right: on == right, left: on != right, ..idle };
        let aside = |on: bool| Pad { up: on != right, down: on == right, ..idle };
        let threat = match foe.action {
            Action::Strike(i) => Some(&foe.style.strikes[i]).filter(|a| a.damage > 0 && foe.frame <= a.end),
            _ => None,
        };
        let low = threat.is_some_and(|a| a.level == Level::Low);
        let guard = |down: bool| Pad { buttons: GUARD, down, ..idle };
        let free = me.action.free();
        // (a press, not a button held)
        let press = |pad: Pad| if free && self.tick.is_multiple_of(4) { pad } else { idle };
        let (drill, way) = self.setup.drill;
        pads[1] = match (drill, way) {
            (0, 0) => pads[1],
            (0, 3) if self.wary == 0 => idle,
            (0, 1) => guard(false),
            (0, _) => guard(low),
            (1, 1) => guard(true),
            (1, 2) => guard(threat.is_none() || low),
            (1, 3) if self.wary > 0 => guard(threat.is_none() || low),
            (1, _) => {
                f.open = true;
                guard(true)
            }
            (2, _) => {
                f.lie(way == 1);
                idle
            }
            (3, _) => {
                let side = if way == 0 { idle } else { forward(way == 1) };
                press(Pad { up: true, buttons: GUARD, ..side })
            }
            (4, 0 | 1) => aside(way == 0),
            (4, 2) => {
                // One of the eight ways for two thirds of a second.
                let n = (self.tick / 40).wrapping_mul(0x9e37_79b1) >> 7 & 7;
                let (x, y) = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][n];
                Pad { right: x > 0, left: x < 0, up: y > 0, down: y < 0, ..idle }
            }
            (4, _) => {
                if self.tick % 40 < 4 {
                    aside(way == 3)
                } else {
                    idle
                }
            }
            (5, _) => press(Pad { buttons: [1, 2, 4, 1 | GUARD][way], ..idle }),
            (6, _) => {
                if way == 1 && matches!(me.action, Action::Repelled | Action::Parried) {
                    self.riposte = true;
                }
                if let Some(a) = threat.filter(|a| foe.frame + 5 >= a.start && foe.frame <= a.start) {
                    Pad { buttons: GUARD, ..forward(a.level != Level::Low) }
                } else if self.riposte && free {
                    self.riposte = false;
                    Pad { buttons: 1, ..idle }
                } else {
                    idle
                }
            }
            (_, 0) => std::mem::take(&mut pads[0]),
            _ => pads[1],
        };
    }
    pub fn after(&mut self, f: &Fight) {
        if f.impacts[1].as_ref().is_some_and(|hit| hit.age == 0 && !hit.guarded && !hit.deflected) {
            self.wary = WARY;
        }
        let dummy = &f.actors[1];
        let reeling = matches!(dummy.action, Action::Hurt | Action::Thrown) || dummy.airborne() && self.combo.is_some();
        if reeling && f.combo_damage > 0 {
            self.combo = Some(f.combo_damage);
        } else if let Some(total) = self.combo.take() {
            self.last = Some(total);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fight(picks: [usize; 2]) -> anyhow::Result<Fight> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        let mut f = Fight::on_stage(&root, picks, 20)?;
        f.training = true;
        Ok(f)
    }
    fn run(t: &mut Training, f: &mut Fight, ticks: usize, pad: impl Fn(usize) -> Pad, mut seen: impl FnMut(&Fight)) {
        for i in 0..ticks {
            let mut pads = [pad(i), Pad::default()];
            t.inputs(f, &mut pads);
            f.step(pads);
            t.after(f);
            seen(f);
        }
    }
    #[test]
    #[ignore = "requires a US export in OK_SC2"]
    fn a_shown_move_counts_its_combo_and_comes_again() -> anyhow::Result<()> {
        let mut f = fight([0, 2])?;
        let mut t = Training::default();
        t.show(super::super::pause::Pause::new(0), (0, 0), &mut f);
        assert!(!t.playback.is_empty());
        let mut most = 0;
        for _ in 0..52 {
            let mut pads = Default::default();
            t.inputs(&mut f, &mut pads);
            f.step(pads);
            t.after(&f);
            most = most.max(t.combo.unwrap_or(0));
        }
        assert!(t.playback.is_empty() && most > f.last_damage);
        let mut totals = Vec::new();
        for _ in 0..260 {
            let mut pads = Default::default();
            t.inputs(&mut f, &mut pads);
            f.step(pads);
            t.after(&f);
            if totals.last() != Some(&t.last) {
                totals.push(t.last);
            }
        }
        assert!(totals.starts_with(&[None, Some(most), None, Some(most)]));
        assert!(t.hide().is_some() && t.playback.is_empty());
        Ok(())
    }
    #[test]
    #[ignore = "requires a US export in OK_SC2"]
    fn a_low_throw_is_shown_on_a_crouching_opponent() -> anyhow::Result<()> {
        let mut f = fight([11, 2])?;
        let mut t = Training::default();
        for index in [5, 6] {
            t.show(super::super::pause::Pause::new(0), (3, index), &mut f);
            run(&mut t, &mut f, 60, |_| Pad::default(), |_| {});
            assert!(f.throw_phase().is_some());
        }
        t.play(&mut f);
        let mut pads = [Pad::default(), Pad { right: true, ..Default::default() }];
        t.inputs(&mut f, &mut pads);
        assert!(pads[1].right && !pads[1].down);
        Ok(())
    }
    #[test]
    #[ignore = "requires a US export in OK_SC2"]
    fn the_opponent_does_what_it_is_set_to() -> anyhow::Result<()> {
        let mut f = fight([0, 2])?;
        let a = |i: usize| Pad { buttons: u8::from(i % 60 < 2), ..Pad::default() };
        let low = |i: usize| Pad { down: true, buttons: 4 * u8::from(i % 60 < 2), ..Pad::default() };
        let idle = |_: usize| Pad::default();
        // (hits, guarded, and the actions of the opponent)
        let mut watch = |drill: (usize, usize), pad: &dyn Fn(usize) -> Pad| {
            let mut t = Training::new(Setup { drill, ..Setup::default() });
            t.reset(&mut f);
            f.practice_distance(1.16).unwrap();
            let (mut hits, mut guarded, mut acts, start) = (0, 0, Vec::new(), f.actors[1].position);
            let mut far = 0_f32;
            run(&mut t, &mut f, 180, pad, |f| {
                if let Some(h) = f.impacts[1].as_ref().filter(|h| h.age == 0) {
                    (hits, guarded) = (hits + i32::from(!h.guarded && !h.deflected), guarded + i32::from(h.guarded));
                }
                acts.push(f.actors[1].action);
                far = far.max(f.actors[1].position.distance(start));
            });
            (hits, guarded, acts, far)
        };
        let (hits, guarded, ..) = watch((0, 0), &a);
        assert!(hits > 1 && guarded == 0);
        assert!(matches!(watch((0, 1), &a), (0, 1.., ..)));
        assert!(watch((0, 1), &low).0 > 0);
        assert!(matches!(watch((0, 2), &low), (0, 1.., ..)));
        let (hits, guarded, ..) = watch((0, 3), &a);
        assert!(hits > 0 && guarded > 0);
        let (hits, guarded, acts, _) = watch((1, 0), &low);
        assert!(hits > 0 && guarded == 0 && acts.contains(&Action::Crouch));
        assert!(matches!(watch((1, 1), &low), (0, 1.., ..)));
        for way in 0..2 {
            assert!(watch((2, way), &idle).2[20..].iter().all(|a| *a == Action::Down));
        }
        for way in 0..3 {
            assert!(watch((3, way), &idle).2.contains(&Action::Jump(way)));
        }
        for way in 0..5 {
            assert!(watch((4, way), &idle).3 > 0.5, "way {way}");
        }
        for way in 0..3 {
            assert!(watch((5, way), &idle).2.iter().any(|a| matches!(a, Action::Strike(_))));
        }
        assert!(watch((5, 3), &idle).2.iter().any(|a| matches!(a, Action::Reach(_) | Action::Throwing)));
        assert!(watch((6, 0), &a).2.contains(&Action::Repelled));
        let acts = watch((6, 1), &a).2;
        let at = acts.iter().position(|a| *a == Action::Repelled).unwrap();
        assert!(acts[at..].iter().any(|a| matches!(a, Action::Strike(_))));
        assert!(watch((7, 0), &a).2.iter().any(|a| matches!(a, Action::Strike(_))));
        Ok(())
    }
}
