//! Hash simulation state using the same widths on wasm and native.
use super::{melee::Melee, Actor, Fight};
use std::hash::{Hash, Hasher};
struct Digest(u64);
impl Hasher for Digest {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
    fn write_isize(&mut self, x: isize) {
        self.write_i64(x as i64);
    }
}
impl Actor {
    fn digest(&self, mut h: &mut Digest) {
        (
            self.slot,
            self.style.owner,
            self.action,
            self.frame,
            self.life,
            self.landed,
            &self.input,
            self.follow,
            self.stance_follow,
            self.entered,
            self.queue,
            (self.charge, self.charge_broken, self.owed, self.taunts),
        )
            .hash(&mut h);
        (self.position.to_array().map(f32::to_bits), self.elevation.to_bits(), self.yaw.to_bits(), self.fall_distance.to_bits()).hash(&mut h);
        self.travel.hash(&mut h);
        self.response.hash_fields().hash(&mut h);
        for style in &self.other_styles {
            style.owner.hash(&mut h);
        }
    }
}
impl Fight {
    pub fn checksum(&self, seed: u64) -> u64 {
        let mut h = Digest(seed);
        (self.time, self.freeze, self.result, self.wins, self.target_wins, self.round, self.finished, self.opening, self.ring_out, self.shoe_contact).hash(&mut h);
        self.right.to_array().map(f32::to_bits).hash(&mut h);
        self.pair.as_ref().map(super::grapple::Pair::hash_fields).hash(&mut h);
        for p in &self.actors {
            p.digest(&mut h);
        }
        h.finish()
    }
}
impl Melee {
    pub fn checksum(&self, seed: u64) -> u64 {
        let mut h = Digest(seed);
        (self.time, self.result, self.wins, self.round, self.finished, self.opening, self.beaten.map(|b| b.map(|b| b.0)), self.ring_out, self.locks, self.aiming).hash(&mut h);
        self.right.to_array().map(f32::to_bits).hash(&mut h);
        for d in &self.duels {
            (d.seats, d.mutual, d.freeze, d.right.to_array().map(f32::to_bits), d.pair.as_ref().map(super::grapple::Pair::hash_fields)).hash(&mut h);
        }
        for p in &self.actors {
            p.digest(&mut h);
        }
        h.finish()
    }
}
