//! Soul Charge: A+B+K gathers power for the next blow.
//! Times, levels and factors come from the US program (action 137).
use super::{commands::Key, commands::GUARD, Action, Actor};

/// The power kept for the next blow.
#[derive(Default, Clone, Copy, Hash, Debug, PartialEq)]
pub struct Charge {
    /// 1 yellow, 2 green, 3 blue.
    pub level: u8,
    left: u8,
    /// How far the green one was led, of 44.
    part: u8,
}
impl Charge {
    /// Which stage the gathering has reached.
    pub(super) fn stage(frame: usize) -> u8 {
        match frame {
            0..=30 => 1,
            31..=74 => 2,
            _ => 3,
        }
    }
    fn gathered(frame: usize) -> Self {
        let level = Self::stage(frame);
        let part = if level == 2 { (frame - 31) as u8 } else { 0 };
        let left = match level {
            1 => 90,
            2 => 90 + (90 * u32::from(part) / 44) as u8,
            _ => 180,
        };
        Self { level, left, part }
    }
    /// How much of its time is left, of 1.
    pub(super) fn left(self) -> f32 {
        let whole = match self.level {
            0 => return 0.,
            1 => 90,
            2 => 90 + (90 * u32::from(self.part) / 44) as u8,
            _ => 180,
        };
        f32::from(self.left) / f32::from(whole)
    }
    pub(super) fn wane(&mut self) {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            *self = Self::default();
        }
    }
    /// The factor of a blow's damage, and whether it counts as a counter.
    /// None: the defender's own state decides.
    pub(super) fn blow(self) -> Option<(f32, bool)> {
        match self.level {
            3 => Some((1.5, true)),
            2 => Some((1. + 0.3 * f32::from(self.part) / 44., false)),
            // shortcut: the yellow charge only strengthens the attacks with a Guard Impact of their own, which the fight does not have yet
            _ => None,
        }
    }
}
impl Actor {
    /// The stage that glows, and whether it is still being gathered.
    pub fn aura(&self) -> Option<(u8, bool)> {
        if self.action == Action::Charge {
            return Some((Charge::stage(self.frame), true));
        }
        (self.charge.level > 0).then_some((self.charge.level, false))
    }
    pub(super) fn begin_charge(&mut self) {
        self.set(Action::Charge);
        self.charge = Charge::default();
        self.queue = None;
    }
    /// One tick of the gathering. False once the fighter is free again.
    pub(super) fn gather(&mut self, key: Option<Key>) -> bool {
        let guard = self.input.buttons() & GUARD != 0;
        self.charge_broken |= guard && self.frame < 15;
        if self.charge_broken && self.frame >= 14 {
            self.set(Action::Idle);
            return false;
        }
        let stop = guard && self.frame >= 15 || self.frame >= 30 && (key.is_some() || self.input.directed());
        if stop || self.frame >= self.clip().ticks {
            self.charge = Charge::gathered(self.frame);
            self.set(Action::Idle);
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Fight, Pad, LIFE};
    use super::*;
    use anyhow::Result;

    #[test]
    fn levels_grow_and_fade() {
        for (frame, level, ticks, percent) in [(20, 1, 90, None), (31, 2, 90, Some((1., false))), (74, 2, 177, Some((1. + 0.3 * 43. / 44., false))), (75, 3, 180, Some((1.5, true)))] {
            let mut c = Charge::gathered(frame);
            assert_eq!((c.level, c.blow()), (level, percent), "{frame}");
            for _ in 1..ticks {
                c.wane();
            }
            assert!(c.level > 0);
            c.wane();
            assert_eq!(c, Charge::default());
        }
    }

    #[test]
    #[ignore = "requires a US disc export in OK_SC2"]
    fn charge_strengthens_one_blow_and_can_be_given_up() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        let press = |f: &mut Fight, buttons, ticks| {
            for _ in 0..ticks {
                f.step([Pad { buttons, ..Default::default() }, Pad::default()]);
            }
        };
        for slot in 0..24 {
            let mut f = Fight::on_stage(&root, [slot, 0], 20)?;
            f.opening = 0;
            press(&mut f, 0, 2);
            press(&mut f, 7, 2);
            assert_eq!(f.actors[0].aura(), Some((1, true)), "slot {slot}");
            // G within the first quarter of a second gives it up
            let mut broken = f.clone();
            press(&mut broken, 8, 3);
            press(&mut broken, 0, 30);
            assert_eq!(broken.actors[0].aura(), None, "slot {slot}");
            for _ in 0..200 {
                press(&mut f, 0, 1);
                if f.actors[0].action != Action::Charge {
                    break;
                }
            }
            assert_eq!(f.actors[0].aura(), Some((3, false)), "slot {slot}");
            let mut plain = f.clone();
            plain.actors[0].charge = Charge::default();
            let mut lost = [0; 2];
            for (lost, f) in lost.iter_mut().zip([&mut f, &mut plain]) {
                f.actors[1].position = f.actors[0].position + (f.actors[1].position - f.actors[0].position).normalize() * 1.1;
                press(f, 1, 2);
                press(f, 0, 40);
                *lost = LIFE - f.actors[1].life;
            }
            // (some fighters' A has a second hit, which the charge no longer helps)
            assert!(lost[1] > 0 && lost[0] > lost[1], "slot {slot}: {lost:?}");
            assert_eq!(f.actors[0].aura(), None, "slot {slot}");
        }
        Ok(())
    }
}
