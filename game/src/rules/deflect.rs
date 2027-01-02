//! Attacks and stances that turn blows away by themselves, and blades that clash.
//! The scripts set a code for some frames; the US program knows which blows each code turns away.
use super::{collision, reaction, routes::MotionClock, Action, Actor, Fight, Impact};
use glam::Vec3;
use std::ops::RangeInclusive;

/// How a blow is swung: its targets, its direction and its strength from the hit record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Swing {
    targets: u16,
    way: u16,
    /// 0..=8 for the one family of blows, 9..=17 for the other.
    mark: Option<u16>,
}
impl Swing {
    pub fn read(r: &[u8]) -> Self {
        let half = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]);
        Self { targets: half(50), way: half(52), mark: (half(78) != 0xffff).then_some(half(78) & 0x7fff) }
    }
    fn strength(self, charge: u8) -> Option<(bool, u16)> {
        let mark = self.mark?;
        let second = mark >= 9;
        let power = if second { mark - 9 } else { mark };
        Some((second, if power > 0 { (power + u16::from(charge)).min(8) } else { 0 }))
    }
    /// Whether two blows that are out at once can only meet each other.
    pub fn clashes(self, other: Self, charges: [u8; 2]) -> bool {
        let met = match (self.strength(charges[0]), other.strength(charges[1])) {
            (Some((a, x)), Some((b, y))) => a == b && x > 0 && y > 0,
            _ => false,
        };
        met && self.way == other.way && matches!(self.way, 1 | 2 | 4 | 8) && self.targets & 24 != 0 && other.targets & 24 != 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Deflect {
    window: RangeInclusive<usize>,
    code: u8,
}
impl Deflect {
    /// `[8, from, to] between` before `[12, code] set`.
    pub fn read(script: &[u8], clock: &MotionClock) -> Option<Self> {
        let sets = |w: &[u8]| w[..4] == [0x8b, 0, 12, 0x8b] && w[4] == 0 && w[6..] == [0x25, 0x14, 2];
        let at = script.windows(9).position(|w| sets(w) && w[5] != 0)?;
        let code = script[at + 5];
        let number = |b: &[u8]| usize::from(u16::from_be_bytes([b[1], b[2]]));
        let range = script[..at].windows(12).rposition(|w| w[..3] == [0x8b, 0, 8] && matches!(w[3], 0x89 | 0x8b) && matches!(w[6], 0x89 | 0x8b) && w[9..] == [0xa5, 1, 3]);
        let (from, to) = match range {
            Some(i) if at - i <= 48 => (number(&script[i + 3..]), number(&script[i + 6..])),
            // set as it begins, until the frame that clears it
            _ => {
                let clears = |w: &[u8]| w[..4] == [0x8b, 0, 8, 0x89] && w[6..9] == [0xa5, 1, 2] && w[12..] == [0x8b, 0, 12, 0x8b, 0, 0, 0x25, 0x14, 2];
                let end = script.windows(21).find(|w| clears(w))?;
                (0, number(&end[3..]).checked_sub(1)?)
            }
        };
        // (numbers from 0x7000 stand for the first and the last frame)
        let from = if from >= 0x7000 { 0 } else { from };
        let to = if to >= 0x7000 { usize::MAX } else { clock.elapsed(to + 1).saturating_sub(1) };
        (from <= to).then(|| Self { window: clock.elapsed(from)..=to, code })
    }
    fn turns(&self, blow: Swing) -> bool {
        let t = blow.targets;
        if t & 24 == 0 || t & 256 != 0 {
            return false;
        }
        let second = blow.mark.is_some_and(|m| m >= 9);
        let first = blow.mark.is_some_and(|m| m < 9);
        match self.code {
            16 => t & 8 != 0 && first,
            18 => t & 8 != 0 && second,
            19 => t & 2 != 0 && second,
            21 | 65 | 74 => t & 8 != 0,
            66 => t & 1 != 0,
            67 => t & 11 == 11,
            68 | 75 => t & 2 != 0,
            73 => t & 8 != 0 && blow.way & 16 != 0,
            _ => false,
        }
    }
}
/// What becomes of a blow that met a deflecting attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Turned {
    /// The attacker is thrown off.
    Away,
    /// It only passes.
    Past,
}
impl Actor {
    pub(super) fn turns(&self, blow: Swing, heading: Vec3) -> Option<Turned> {
        let Action::Strike(id) = self.action else { return None };
        let deflect = self.style.strikes[id].deflect.as_ref()?;
        let met = deflect.window.contains(&self.frame) && !self.airborne() && reaction::direction(self.yaw, heading) == 0 && deflect.turns(blow);
        met.then_some(if deflect.code < 64 { Turned::Away } else { Turned::Past })
    }
}

impl Fight {
    /// Where the blades of two like blows meet.
    pub(super) fn clash(&self, last: &[Option<collision::Pose>; 2]) -> Option<Vec3> {
        let [p, q] = &self.actors;
        let [a, b] = [&p.style.strikes[p.active()?], &q.style.strikes[q.active()?]];
        let facing = |p: &Actor, other: &Actor| reaction::direction(p.yaw, p.position - other.position) != 3;
        let like = a.swing.clashes(b.swing, [p.charge.level, q.charge.level]) && facing(p, q) && facing(q, p);
        // (the program, too, only asks about the first fighter)
        like.then(|| collision::meets_blade(q, p, b.mask, [last[1].as_ref(), last[0].as_ref()]))?
    }
    /// Both blows are lost and neither fighter is hurt.
    pub(super) fn throw_off(&mut self, point: Vec3, direction: Vec3) {
        let swung = self.actors.each_ref().map(|p| p.active().and_then(|id| p.style.strikes[id].swing.strength(p.charge.level)).unwrap_or_default());
        for i in 0..2 {
            let p = &mut self.actors[i];
            let toward_attacker = if i == 0 { direction } else { -direction };
            let level = p.active().map_or(super::data::Level::Unknown, |id| p.style.strikes[id].level);
            self.impacts[i] = Some(Impact { contact: Some(point), pose: p.pose(), world: p.world(), toward_attacker, level, damage: 0, guarded: true, deflected: true, age: 0 });
            p.landed = true;
            p.charge = Default::default();
            // (each style's script only asks how strong the other's blow was)
            let (second, power) = swung[1 - i];
            p.recoil(second, power >= 4);
        }
        self.freeze = 6;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Fight, Pad, LIFE};
    use super::*;
    use anyhow::Result;

    fn swing(targets: u16, way: u16, mark: u16) -> Swing {
        Swing { targets, way, mark: Some(mark) }
    }
    #[test]
    fn a_window_is_read_from_its_script() {
        let set = [0x8b, 0, 12, 0x8b, 0, 18, 0x25, 0x14, 2];
        let range = [0x8b, 0, 8, 0x89, 0, 5, 0x89, 0, 10, 0xa5, 1, 3, 0x28, 0, 99];
        let clock = MotionClock::default();
        let read = |code: &[u8]| Deflect::read(code, &clock);
        assert_eq!(read(&[&range[..], &set].concat()), Some(Deflect { window: 5..=10, code: 18 }));
        assert_eq!(read(&set), None);
        let clear = [0x8b, 0, 8, 0x89, 0, 10, 0xa5, 1, 2, 0x28, 0, 99, 0x8b, 0, 12, 0x8b, 0, 0, 0x25, 0x14, 2];
        assert_eq!(read(&[&set[..], &clear].concat()), Some(Deflect { window: 0..=9, code: 18 }));
        assert_eq!(read(&clear), None);
    }
    #[test]
    fn only_equal_blows_clash() {
        let [high, other, thrust] = [swing(0x49, 1, 2), swing(0x49, 1, 11), swing(0x49, 16, 2)];
        assert!(high.clashes(high, [0; 2]));
        assert!(!high.clashes(other, [0; 2]) && !high.clashes(swing(0x49, 2, 2), [0; 2]) && !thrust.clashes(thrust, [0; 2]));
        assert!(!high.clashes(swing(0x49, 1, 0), [0, 2]));
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_clash_throws_back_by_the_others_strength() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        for slot in 0..24 {
            let mut f = Fight::on_stage(&root, [slot, slot], 20)?;
            let blow =
                |f: &Fight, i: usize, second: bool, strong: bool| f.actors[i].style.strikes.iter().position(|s| s.swing.strength(0).is_some_and(|(b, p)| b == second && p > 0 && (p >= 4) == strong));
            for second in [false, true] {
                let (Some(a), Some(b)) = (blow(&f, 0, second, false), blow(&f, 1, second, true)) else { continue };
                f.reset();
                for (i, id) in [(0, a), (1, b)] {
                    f.actors[i].set(Action::Strike(id));
                    f.actors[i].frame = f.actors[i].style.strikes[id].start;
                }
                let apart = |f: &Fight| (f.actors[0].position - f.actors[1].position).length();
                let before = apart(&f);
                f.throw_off(Vec3::ZERO, Vec3::X);
                assert_eq!(f.actors.each_ref().map(|p| p.response.row), [Some(506 + usize::from(second)), Some(504 + usize::from(second))], "{slot}");
                let mut ticks = [0; 2];
                for t in 1..120 {
                    f.step([Pad::default(); 2]);
                    for (n, p) in ticks.iter_mut().zip(&f.actors) {
                        if p.action == Action::Hurt {
                            *n = t;
                        }
                    }
                }
                println!("{slot} {second}: free after {ticks:?}, {before:.2} -> {:.2} m", apart(&f));
                assert!(ticks[0] > 0 && ticks[1] > 0 && ticks.iter().all(|t| *t < 110) && apart(&f) > before - 0.05);
            }
        }
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn deflecting_attacks_turn_the_right_blows() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        // Xianghua's row 202 turns the blows of the second family from its fifth frame to its tenth.
        let mut f = Fight::on_stage(&root, [8, 0], 20)?;
        let deflect = |f: &Fight, row| f.actors[0].style.strikes.iter().position(|s| s.row == row && s.deflect.is_some());
        let id = deflect(&f, 202).expect("a deflecting attack");
        let window = f.actors[0].style.strikes[id].deflect.clone().unwrap().window;
        for (family, turned) in [(false, false), (true, true)] {
            f.reset();
            let strike =
                f.actors[1].style.strikes.iter().position(|s| s.damage > 0 && s.swing.mark.is_some_and(|m| (m >= 9) == family) && s.swing.targets == 0x4b && s.blow.accepts(&f.actors[0])).unwrap();
            let start = f.actors[1].style.strikes[strike].start;
            for (i, x) in [(0, -0.5), (1, 0.5)] {
                f.actors[i].position.x = x;
            }
            f.actors[0].action = Action::Strike(id);
            f.actors[0].frame = *window.start();
            f.actors[1].action = Action::Strike(strike);
            f.actors[1].frame = start - 1;
            let mut deflected = false;
            for _ in 0..4 {
                f.step([Pad::default(); 2]);
                deflected |= f.impacts[0].as_ref().is_some_and(|h| h.deflected);
            }
            assert_eq!((deflected, f.actors[0].life == LIFE), (turned, turned), "{family}");
        }
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn the_styles_have_their_deflecting_attacks() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        for slot in 0..24 {
            let f = Fight::on_stage(&root, [slot, 0], 20)?;
            for s in f.actors[0].style.strikes.iter().filter(|s| s.deflect.is_some()) {
                println!("{slot} row {} {:?}", s.row, s.deflect);
            }
        }
        Ok(())
    }
}
