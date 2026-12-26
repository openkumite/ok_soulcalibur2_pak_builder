//! What a weapon of Weapon Master does beside its reach: the rows of the US program's list, applied as it applies them.
use super::{Action, Actor, Fight};
use anyhow::{Context, Result};
use ok_soulcalibur2_converter::{archive, FIGHTER_IDS};
use std::path::Path;

/// The deals of a blow against a fighter who attacks, or gathers or holds a Soul Charge.
pub(super) const COUNTER: f32 = 1.2;

const COUNTERS: u32 = 2;
const COUNTERED: u32 = 4;
const HEALS_GATHERING: u32 = 0x80;
const PAYS_GATHERING: u32 = 0x100;
const CHARGED_PACE: [(u32, f32); 2] = [(0x200, 0.2), (0x400, -0.15)];
const CHARGED_ATTACK: [(u32, f32); 2] = [(0x800, 0.4), (0x1000, 0.7)];
const CHARGED_DEFENCE: [(u32, f32); 2] = [(0x8000, 0.4), (0x10000, 0.8)];
const KEEPS_CHARGE: u32 = 0x7fe00;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Arms {
    /// Factors of the damage given and taken.
    attack: f32,
    defence: f32,
    /// The part of the damage given that heals, or hurts where it is negative.
    absorbs: f32,
    /// The part of the damage taken that the other takes, too.
    returns: f32,
    /// The part that passes a guard, and the part that passes its own.
    pierces: f32,
    leaks: f32,
    /// Life in a second, and what each swing costs.
    second: i32,
    swing: i32,
    /// The Soul Charge from which the marked attacks cannot be guarded.
    pub mark: u8,
    flags: u32,
}
impl Default for Arms {
    fn default() -> Self {
        Self { attack: 1., defence: 1., absorbs: 0., returns: 0., pierces: 0., leaks: 0., second: 0, swing: 0, mark: 3, flags: 0 }
    }
}
impl Arms {
    pub fn load(root: &Path, slot: usize, item: usize) -> Result<Self> {
        // (the first two are the outfits' own, without effects)
        if item < 2 {
            return Ok(Self::default());
        }
        let record = super::data::record(root, 2, 5)?;
        let list = archive::sections(&record).get(4).and_then(|s| s.strip_prefix(b"wpn\0")).and_then(|s| s.get(16..)).context("missing weapon list")?;
        let key = [FIGHTER_IDS[slot], item as u8];
        let Some(row) = list.as_chunks::<60>().0.iter().find(|r| r[48..50] == key) else { return Ok(Self::default()) };
        let word = |at: usize| [row[at], row[at + 1], row[at + 2], row[at + 3]];
        let part = |i: usize| f32::from_le_bytes(word(4 * i));
        anyhow::ensure!((0..6).all(|i| (-1. ..=8.).contains(&part(i))), "invalid weapon list");
        Ok(Self {
            attack: part(0),
            defence: part(1),
            absorbs: part(2),
            returns: part(3),
            pierces: part(4),
            leaks: part(5),
            second: i32::from(row[53] as i8),
            swing: i32::from(row[54] as i8),
            mark: row[56],
            flags: u32::from_le_bytes(word(40)),
        })
    }
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    /// Every blow is a counter, by the weapon of the one or the other.
    pub fn counters(&self, other: &Self) -> bool {
        self.has(COUNTERS) || other.has(COUNTERED)
    }
    /// The charge's own factor, of which `left` remains, for the damage given.
    pub fn charged(&self, usual: f32, left: f32) -> f32 {
        CHARGED_ATTACK.iter().rfind(|(flag, _)| self.has(*flag)).map_or(usual, |(_, by)| 1. + by * left)
    }
    /// How fast a charge, of which `left` remains, lets its owner move.
    pub fn pace(&self, left: f32) -> f32 {
        CHARGED_PACE.iter().find(|(flag, _)| self.has(*flag)).map_or(1., |(_, by)| 1. + by * left)
    }
    pub fn keeps_charge(&self) -> bool {
        self.has(KEEPS_CHARGE)
    }
}
impl Actor {
    /// `power` after both weapons.
    pub(super) fn against(&self, other: &Self, power: f32) -> i32 {
        let left = other.charge.left();
        let shield = CHARGED_DEFENCE.iter().rfind(|(flag, _)| other.arms.has(*flag)).map_or(1., |(_, by)| 1. + by * left);
        (power * self.arms.attack * other.arms.defence / shield).round() as i32
    }
    /// What of `power` passes the other's guard.
    pub(super) fn through(&self, other: &Self, power: i32) -> i32 {
        (power as f32 * (self.arms.pierces + other.arms.leaks).min(1.)).round() as i32
    }
}
impl Fight {
    /// `damage` was dealt by `i`: what comes back to them, at the end of the tick.
    pub(super) fn share(&mut self, i: usize, damage: i32) {
        let by = self.actors[i].arms.absorbs - self.actors[1 - i].arms.returns;
        self.actors[i].owed += 60 * (damage as f32 * by).round() as i32;
    }
    fn gain(&mut self, i: usize, life: i32) {
        // (who is beaten stays so)
        let most = self.mission.as_ref().map_or(super::LIFE, |m| m.max_life[i]);
        let p = &mut self.actors[i];
        if p.life > 0 && life != 0 {
            p.life = (p.life + life).clamp(0, most.max(p.life));
        }
    }
    /// What the weapons give and take in a tick.
    pub(super) fn wear(&mut self) {
        for i in 0..2 {
            let p = &mut self.actors[i];
            // in sixtieths
            p.owed += p.arms.second;
            if p.action == Action::Charge {
                p.owed += if p.arms.has(HEALS_GATHERING) { 24 } else { 0 } - if p.arms.has(PAYS_GATHERING) { 12 } else { 0 };
            }
            let mut life = p.owed / 60;
            p.owed %= 60;
            if let Action::Strike(id) = p.action
                && p.frame == p.style.strikes[id].start
                && p.style.strikes[id].damage > 0
            {
                life -= p.arms.swing;
            }
            self.gain(i, life);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Pad, LIFE};
    use super::*;

    fn duel(items: [usize; 2]) -> Result<Fight> {
        duel_of([0, 0], items)
    }
    fn duel_of(slots: [usize; 2], items: [usize; 2]) -> Result<Fight> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").context("set OK_SC2")?);
        let mut f = Fight::equipped(&root, slots, 20, items)?;
        for (p, x) in f.actors.iter_mut().zip([-0.5, 0.5]) {
            p.position.x = x;
        }
        Ok(f)
    }
    /// Both lives after the first fighter's A.
    fn slash(f: &mut Fight, guard: bool) -> [i32; 2] {
        for tick in 0..60 {
            f.step([Pad { buttons: u8::from(tick == 0), ..Default::default() }, Pad { buttons: if guard { 8 } else { 0 }, ..Default::default() }]);
        }
        f.actors.each_ref().map(|p| p.life)
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn weapons_do_what_is_said_of_them() -> Result<()> {
        let [_, other] = slash(&mut duel([0, 0])?, false);
        let plain = LIFE - other;
        assert!(plain > 0);
        let part = |by: f32| LIFE - (plain as f32 * by).round() as i32;
        // "Good offense", "Good defense", "Powerful single strikes, but requires energy"
        assert_eq!(slash(&mut duel([2, 0])?, false), [LIFE, part(1.3)]);
        assert_eq!(slash(&mut duel([0, 5])?, false), [LIFE, part(0.7)]);
        assert_eq!(slash(&mut duel([6, 0])?, false), [LIFE - 3, part(COUNTER)]);
        // "Penetrates defenses"
        assert_eq!(slash(&mut duel([7, 0])?, true), [LIFE, part(0.2)]);
        assert_eq!(slash(&mut duel([0, 0])?, true), [LIFE; 2]);
        // Maxi's passes 40% of what it deals, 130%
        let dealt = |item| -> Result<i32> { Ok(LIFE - slash(&mut duel_of([3, 0], [item, 0])?, item == 9)[1]) };
        assert_eq!(dealt(9)?, ((dealt(0)? as f32 * 1.3).round() * 0.4).round() as i32);
        // three in a second, up to the end
        let mut f = duel([9, 0])?;
        f.actors[0].life = 4;
        (0..60).for_each(|_| f.step(Default::default()));
        assert_eq!(f.actors[0].life, 1);
        (0..60).for_each(|_| f.step(Default::default()));
        assert_eq!((f.actors[0].life, f.result), (0, Some(1)));
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn every_weapon_has_its_row() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").context("set OK_SC2")?);
        let some = (0..24).flat_map(|slot| (2..12).map(move |item| (slot, item)));
        let changed = some.map(|(slot, item)| Arms::load(&root, slot, item)).collect::<Result<Vec<_>>>()?.into_iter().filter(|a| *a != Arms::default()).count();
        assert!(changed > 180, "{changed}");
        Ok(())
    }
}
