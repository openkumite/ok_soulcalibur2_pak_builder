//! Yoshimitsu's taunt. Its program is only a selector: on its first tick it goes over to one of thirteen poses.
//! Without more ado that is one of the first two. His K+G grab (one of its two paired motions) earns three special
//! taunts, drawn from the rest, and some of those attack.
use super::routes::POSES;

/// The taunt's strike and the poses it goes on to.
pub(super) type Poses = (usize, [usize; POSES]);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Taunts {
    /// How many special ones are left, and which comes next.
    pub left: u8,
    next: u8,
    drawn: u32,
}
impl Taunts {
    /// The disc's draw includes the limit. This one comes from the fight alone, so that it is the same on both computers.
    fn draw(&mut self, seed: u32, limit: u8) -> u8 {
        self.drawn = (self.drawn ^ seed).wrapping_mul(0x9e37_79b1).rotate_left(15).wrapping_add(0x5343_3255);
        ((self.drawn >> 8) % (u32::from(limit) + 1)) as u8
    }
    pub fn earn(&mut self, seed: u32) {
        self.left = 3;
        self.next = 4 + self.draw(seed, 8);
    }
    pub fn pose(&mut self, seed: u32, poses: &[usize; POSES]) -> usize {
        if self.left == 0 {
            return poses[usize::from(self.draw(seed, 1))];
        }
        let pose = poses[usize::from(self.next)];
        self.left -= 1;
        if self.left > 0 {
            self.next = 3 + self.draw(seed, 9);
        }
        pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        rules::{Action, Fight, LIFE},
        Pad,
    };
    use anyhow::{Context as _, Result};
    #[test]
    fn special_taunts_are_earned() {
        let poses = std::array::from_fn(|i| i);
        let mut t = Taunts::default();
        let mut seen = [0; POSES];
        for n in 0..400 {
            assert!(t.pose(n, &poses) < 2);
            t.earn(n);
            for k in 0..3 {
                let p = t.pose(n, &poses);
                assert!(p >= if k == 0 { 4 } else { 3 });
                seen[p] += 1;
            }
            assert_eq!(t.left, 0);
        }
        assert!(seen[3..].iter().all(|&n| n > 40), "{seen:?}");
    }
    /// A taunt is one of two poses; the K+G grab earns three of the special ones, and a new round takes them back.
    #[test]
    #[ignore = "requires OK_SC2"]
    fn yoshimitsus_grab_earns_three_special_taunts() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").context("OK_SC2")?);
        for slot in 0..24 {
            let f = Fight::on_stage(&root, [slot, 0], 20)?;
            let s = &f.actors[0].style;
            assert_eq!((s.taunt.is_some(), s.throws.iter().any(|t| t.earns_taunts)), (s.owner == 9, s.owner == 9), "{slot}");
        }
        let mut f = Fight::on_stage(&root, [9, 0], 20)?;
        f.training = true;
        let (taunt, poses) = f.actors[0].style.taunt.unwrap();
        for &p in &poses {
            let s = &f.actors[0].style.strikes[p];
            println!("row {} ticks {} damage {} {}..{} next {:?} links {} {:?}", s.row, s.duration, s.damage, s.start, s.end, s.next, s.links.len(), s.deflect);
        }
        let taunts = |f: &mut Fight| {
            f.time = 0;
            f.actors[1].life = LIFE;
            for _ in 0..400 {
                if f.actors[0].action == Action::Idle && f.actors[1].action == Action::Idle {
                    break;
                }
                f.step([Pad::default(); 2]);
            }
            f.step([Pad { buttons: 12, ..Default::default() }, Pad::default()]);
            for _ in 0..12 {
                if let Action::Strike(i) = f.actors[0].action {
                    assert_ne!(i, taunt);
                    return poses.iter().position(|&p| p == i).expect("not a pose");
                }
                f.step([Pad::default(); 2]);
            }
            panic!("no taunt: {:?}", f.actors[0].action);
        };
        for _ in 0..6 {
            assert!(taunts(&mut f) < 2);
        }
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..12 {
            f.reset();
            assert_eq!(f.actors[0].taunts, Default::default());
            f.practice_distance(0.9 + n as f32 * 0.01)?;
            f.step([Pad { buttons: 12, right: true, ..Default::default() }, Pad::default()]);
            for _ in 0..60 {
                f.step([Pad::default(); 2]);
            }
            assert_eq!(f.actors[0].taunts.left, 3, "{n} {:?}", f.actors[0].action);
            for k in 0..3 {
                let p = taunts(&mut f);
                assert!(p >= 3, "{n} {k} {p}");
                seen.insert(p);
            }
            assert!(taunts(&mut f) < 2, "{n}");
        }
        println!("special poses {seen:?}");
        assert!(seen.len() >= 8, "{seen:?}");
        Ok(())
    }
}
