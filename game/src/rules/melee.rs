//! Four fighters at once, each for itself or two against two: OpenKumite's own, the original's fights are of two.
//!
//! Every fighter still in the round faces one enemy, and the rules for two decide what happens between them. Two who
//! face each other share a duel. Whoever faces somebody busy with another has a duel of its own with that fighter as it
//! stands: only its blow or grab goes over to the real one, which then turns on it.
use super::{cpu::Brain, *};
use ok_pak_common::input::TARGET;
use ok_pak_party::SEATS;

/// Another enemy must be this much nearer to become the target.
const NEARER: f32 = 0.75;
/// Two standing fighters who do not face each other keep this far apart.
const ROOM: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Free,
    /// Seats 0 and 1 against 2 and 3.
    Teams,
}
impl Rule {
    pub fn team(self, seat: usize) -> usize {
        if self == Self::Teams {
            seat / 2
        } else {
            seat
        }
    }
}

/// What a `Fight` keeps from tick to tick about its two together.
#[derive(Clone)]
pub(super) struct Duel {
    /// Who faces whom.
    pub seats: [usize; 2],
    /// The second faces the first, too.
    pub mutual: bool,
    pub freeze: u8,
    pub right: Vec3,
    pub pair: Option<grapple::Pair>,
}

/// Clones are rollback checkpoints.
#[derive(Clone)]
pub struct Melee {
    pub rule: Rule,
    pub actors: [Actor; SEATS],
    pub impacts: [Option<Impact>; SEATS],
    pub(super) duels: Vec<Duel>,
    /// The enemy a player chose with TARGET: faced until it is out, however near another comes.
    pub locks: [Option<usize>; SEATS],
    /// TARGET was held a tick ago.
    pub(super) aiming: [bool; SEATS],
    /// Out of the round: for how long, and which way its enemy is.
    pub(super) beaten: [Option<(usize, Vec3)>; SEATS],
    pub ring_out: [bool; SEATS],
    pub time: usize,
    pub round: u8,
    /// Rounds won by each team.
    pub wins: [u8; SEATS],
    /// The team that won the round; `SEATS`: nobody.
    pub result: Option<usize>,
    pub finished: usize,
    pub opening: usize,
    /// The screen's right.
    pub right: Vec3,
    /// The computer's fighters.
    brains: [Option<Brain>; SEATS],
    /// Makes one match differ from another.
    chance: u32,
    profile: usize,
    arena: Arc<arena::Arena>,
}

impl Melee {
    pub const WINS: u8 = 2;

    /// `cpu`: which seats the computer plays, and its profile.
    pub fn new(root: &Path, picks: [usize; SEATS], stage: usize, rule: Rule, cpu: [bool; SEATS], profile: usize) -> Result<Self> {
        anyhow::ensure!(STAGES.contains(&stage), "unknown arena record");
        let mut actors = Vec::new();
        for (i, &slot) in picks.iter().enumerate() {
            actors.push(Actor::new(root, slot, stage + 3 * i + picks[(i + 1) % SEATS] % 18, 0)?);
        }
        let Ok(actors) = actors.try_into() else { anyhow::bail!("four fighters") };
        let mut m = Self {
            rule,
            actors,
            impacts: Default::default(),
            duels: Vec::new(),
            locks: [None; SEATS],
            aiming: [false; SEATS],
            beaten: [None; SEATS],
            ring_out: [false; SEATS],
            time: 0,
            round: 1,
            wins: [0; SEATS],
            result: None,
            finished: 0,
            opening: 0,
            right: Vec3::X,
            brains: cpu.map(|on| on.then(Brain::default)),
            chance: 0,
            profile,
            arena: Arc::new(arena::Arena::load(root, stage)?),
        };
        m.reset();
        Ok(m)
    }

    /// Lets the computer play this match unlike the last; the same everywhere for those apart.
    pub fn chance(&mut self, seed: u32) {
        self.chance = seed;
        self.reset_brains();
    }
    fn reset(&mut self) {
        self.impacts = Default::default();
        self.duels.clear();
        self.beaten = [None; SEATS];
        self.locks = [None; SEATS];
        self.ring_out = [false; SEATS];
        (self.time, self.result, self.finished, self.opening, self.right) = (0, None, 0, CALL, Vec3::X);
        let x = self.arena.start_x();
        // (as far apart as the arena's floor lets them)
        let depth = [1.1, 0.9, 0.7, 0.5].into_iter().find(|&z| [-x, x].iter().all(|&x| [-z, z].iter().all(|&z| self.arena.height(Vec3::new(x, 0., z)).is_some())));
        for i in 0..2 {
            self.duels.push(Duel { seats: [i, i + 2], mutual: true, freeze: 0, right: Vec3::X, pair: None });
            let mut fight = self.fight(&self.duels[i]);
            fight.reset();
            for (k, mut p) in fight.actors.into_iter().enumerate() {
                p.position.z = if i == 0 { 1. } else { -1. } * depth.unwrap_or(0.5);
                p.elevation = self.arena.height(p.position).unwrap_or(p.elevation);
                self.actors[i + 2 * k] = p;
            }
        }
        self.reset_brains();
    }
    fn reset_brains(&mut self) {
        for (i, brain) in self.brains.iter_mut().enumerate() {
            if let Some(b) = brain {
                *b = Brain::new(self.actors[i].style.owner, i, self.round, self.chance);
            }
        }
    }

    /// Whether fighter `i` is still in the round.
    pub fn alive(&self, i: usize) -> bool {
        self.actors[i].life > 0 && !self.ring_out[i]
    }
    pub fn match_over(&self) -> bool {
        self.wins.contains(&Self::WINS)
    }
    /// The team that won the match, once the last round has been seen.
    pub fn over(&self) -> Option<usize> {
        (self.finished > HOLD).then(|| self.wins.iter().position(|&w| w == Self::WINS)).flatten()
    }
    /// How the round ended: the announcer's line and the words.
    pub fn verdict(&self) -> Option<(usize, &'static str)> {
        let winner = self.result?;
        // (the latest to go, who may still be in a throw or a hit stop)
        let last = (0..SEATS).filter(|&i| !self.alive(i)).min_by_key(|&i| self.beaten[i].map_or(0, |b| b.0 + 1));
        Some(if self.time >= LIMIT {
            (18, "TIME'S UP!!")
        } else if last.is_some_and(|i| self.ring_out[i]) {
            (19, "RING OUT!!")
        } else if winner == SEATS {
            (17, "DOUBLE K.O.!!")
        } else if (0..SEATS).all(|i| self.rule.team(i) != winner || self.actors[i].life == LIFE) {
            (21, "PERFECT!!")
        } else {
            (15, "K.O.!!")
        })
    }
    /// The winner, who stands first, and another.
    pub fn winner(&self) -> Option<(usize, Fight)> {
        let team = self.over()?;
        let i = (0..SEATS).filter(|&i| self.rule.team(i) == team).max_by_key(|&i| self.actors[i].life)?;
        let mut f = self.fight(&Duel { seats: [i, (i + 1) % SEATS], mutual: true, freeze: 0, right: self.right, pair: None });
        (f.wins, f.result) = ([f.target_wins, 0], Some(0));
        Some((i, f))
    }
    #[cfg(test)]
    fn floor_height(&self, point: Vec3) -> Option<f32> {
        self.arena.height(point)
    }
    /// The ends of what the camera has to show, left and right: those still in the round.
    pub fn span(&self) -> [Vec3; 2] {
        let some = (0..SEATS).any(|i| self.alive(i));
        let seen: Vec<Vec3> = (0..SEATS).filter(|&i| self.alive(i) || !some).map(|i| self.actors[i].position + Vec3::Y * self.actors[i].elevation).collect();
        let away = self.right.cross(Vec3::Y);
        let range = |axis: Vec3| seen.iter().map(|p| p.dot(axis)).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let ((x0, x1), (z0, z1)) = (range(self.right), range(away));
        let height = seen.iter().map(|p| p.y).sum::<f32>() / seen.len() as f32;
        let mid = self.right * (x0 + x1) * 0.5 + away * (z0 + z1) * 0.5 + Vec3::Y * height;
        // (one nearer to the camera needs it further back)
        let half = self.right * ((x1 - x0) * 0.5 + (z1 - z0) * 0.35);
        [mid - half, mid + half]
    }

    /// A `Fight` of the duel's two as they stand.
    fn fight(&self, d: &Duel) -> Fight {
        let mut f = Fight::from_actors(d.seats.map(|i| self.actors[i].clone()), self.arena.clone());
        (f.time, f.round, f.freeze, f.finished) = (self.time, self.round, d.freeze, self.finished);
        (f.right, f.pair) = (d.right, d.pair.clone());
        f.reaches = if d.mutual { [true; 2] } else { [self.alive(d.seats[1]) && !self.held(d.seats[1]), false] };
        f
    }
    /// Any two of them, to look at.
    pub fn view(&self) -> Fight {
        self.fight(&self.duels.first().cloned().unwrap_or(Duel { seats: [0, 1], mutual: true, freeze: 0, right: self.right, pair: None }))
    }
    /// The duel in which fighter `i` acts, and as which of the two.
    fn duel_of(&self, i: usize) -> Option<(usize, usize)> {
        self.duels.iter().enumerate().find_map(|(n, d)| if d.seats[0] == i { Some((n, 0)) } else { (d.mutual && d.seats[1] == i).then_some((n, 1)) })
    }
    fn target(&self, i: usize) -> Option<usize> {
        self.duel_of(i).map(|(n, k)| self.duels[n].seats[1 - k])
    }
    /// In a throw, into which nobody else can reach.
    fn held(&self, i: usize) -> bool {
        self.duel_of(i).is_some_and(|(n, _)| self.duels[n].pair.is_some())
    }
    fn enemies(&self, i: usize, t: usize) -> bool {
        self.rule.team(i) != self.rule.team(t)
    }
    fn gap(&self, i: usize, t: usize) -> Vec3 {
        (self.actors[t].position - self.actors[i].position).with_y(0.)
    }

    /// Fighter `i` faces nobody; who faced it goes on facing it.
    fn leave(&mut self, i: usize) {
        let Some((n, k)) = self.duel_of(i) else { return };
        let d = &mut self.duels[n];
        if d.mutual {
            (d.seats, d.mutual, d.pair) = ([d.seats[1 - k], i], false, None);
        } else {
            self.duels.remove(n);
        }
    }
    fn face(&mut self, i: usize, t: usize) {
        self.leave(i);
        if let Some(d) = self.duels.iter_mut().find(|d| d.seats == [t, i]) {
            d.mutual = true;
        } else {
            let gap = self.gap(i, t).normalize_or(self.right);
            let right = if gap.dot(self.right) < 0. { -gap } else { gap };
            self.duels.push(Duel { seats: [i, t], mutual: false, freeze: 0, right, pair: None });
        }
    }
    /// The nearest enemy left, the present one while no other is clearly nearer.
    fn nearest(&self, i: usize) -> Option<usize> {
        let now = self.target(i);
        let far = |t: usize| self.gap(i, t).length() * if Some(t) == now { NEARER } else { 1. };
        (0..SEATS).filter(|&t| self.enemies(i, t) && self.alive(t)).min_by(|&a, &b| far(a).total_cmp(&far(b)))
    }

    /// A press of TARGET chooses the enemy after the present one. No move may see the button.
    fn choose(&mut self, input: &mut [Pad; SEATS]) {
        for (i, pad) in input.iter_mut().enumerate() {
            let held = pad.buttons & TARGET != 0;
            pad.buttons &= !TARGET;
            let pressed = held && !self.aiming[i];
            self.aiming[i] = held;
            if self.locks[i].is_some_and(|t| !self.alive(t)) {
                self.locks[i] = None;
            }
            if pressed
                && self.alive(i)
                && let Some(now) = self.locks[i].or_else(|| self.target(i))
                && let Some(next) = (1..SEATS).map(|k| (now + k) % SEATS).find(|&t| self.enemies(i, t) && self.alive(t))
            {
                self.locks[i] = Some(next);
            }
        }
    }

    /// `input`: as the screen shows it.
    pub fn step(&mut self, mut input: [Pad; SEATS]) {
        for slot in &mut self.impacts {
            if let Some(hit) = slot {
                hit.age += 1;
                if hit.age >= Impact::TICKS {
                    *slot = None;
                }
            }
        }
        self.choose(&mut input);
        if self.opening > 0 {
            self.opening -= 1;
            for p in &mut self.actors {
                p.frame = (p.frame + 1) % p.style.idle.ticks;
            }
            return;
        }
        if self.result.is_some() {
            self.finish();
            return;
        }
        for i in 0..SEATS {
            let busy = self.duel_of(i).is_some_and(|(n, _)| self.duels[n].freeze > 0 || self.duels[n].pair.is_some());
            // (a choice waits until the fighter is free to turn)
            if self.alive(i)
                && !busy
                && self.actors[i].action.free()
                && let Some(t) = self.locks[i].or_else(|| self.nearest(i)).filter(|&t| self.target(i) != Some(t))
            {
                self.face(i, t);
            }
        }
        self.turn_screen();
        self.time += 1;
        self.think(&mut input);
        self.exchange(input);
        self.keep_apart();
        self.drop_beaten();
        self.judge();
    }

    /// The computer's pads.
    fn think(&mut self, input: &mut [Pad; SEATS]) {
        for i in 0..SEATS {
            let Some((n, k)) = self.duel_of(i) else { continue };
            let Some(brain) = self.brains[i].take() else { continue };
            let mut fight = self.fight(&self.duels[n]);
            fight.opponents.profile = self.profile;
            fight.opponents.brains[k] = brain;
            input[i] = fight.cpu(k);
            self.brains[i] = Some(std::mem::take(&mut fight.opponents.brains[k]));
        }
    }

    /// A tick of all the duels, each from the same moment.
    fn exchange(&mut self, input: [Pad; SEATS]) {
        let played: Vec<Fight> = self
            .duels
            .iter()
            .map(|d| {
                let mut f = self.fight(d);
                f.duel(d.seats.map(|i| input[i]));
                f
            })
            .collect();
        let life = self.actors.each_ref().map(|a| a.life);
        let mut struck = [false; SEATS];
        let mut blows = Vec::new();
        for (n, f) in played.into_iter().enumerate() {
            let d = &mut self.duels[n];
            let [i, t] = d.seats;
            (d.freeze, d.right, d.pair) = (f.freeze, f.right, f.pair);
            let met = [0, 1].map(|k| f.impacts[k].is_some() || d.pair.is_some());
            let [a, b] = f.actors;
            let [hit_a, hit_b] = f.impacts;
            self.actors[i] = a;
            self.ring_out[i] |= f.ring_out[0];
            if hit_a.is_some() {
                self.impacts[i] = hit_a;
            }
            if d.mutual {
                (struck[i], struck[t]) = (met[0], met[1]);
                self.actors[t] = b;
                self.ring_out[t] |= f.ring_out[1];
                if hit_b.is_some() {
                    self.impacts[t] = hit_b;
                }
            } else if met[1] {
                blows.push((i, t, b, hit_b, f.ring_out[1]));
            }
        }
        for (i, t, b, hit, out) in blows {
            // (of two blows in one tick both wound, and the one that wounds more says how the struck one reacts)
            let wounds = [&self.actors[t], &b].map(|p| (life[t] - p.life).max(0));
            let both = (life[t] - wounds[0] - wounds[1]).max(0);
            if struck[t] && (wounds[1] <= wounds[0] || self.held(t) || self.actors[t].paired.is_some()) {
                self.actors[t].life = both;
                if let Some((n, _)) = self.duel_of(i)
                    && self.duels[n].pair.take().is_some()
                {
                    self.actors[i].set(Action::Recover);
                    self.actors[i].paired = None;
                }
                continue;
            }
            let twice = std::mem::replace(&mut struck[t], true);
            self.actors[t] = b;
            if twice {
                self.actors[t].life = both;
            }
            self.ring_out[t] |= out;
            if hit.is_some() {
                self.impacts[t] = hit;
            }
            // (whoever was struck from outside in this very tick has turned to another already)
            if self.target(i) == Some(t) {
                self.leave(t);
                if let Some((n, _)) = self.duel_of(i) {
                    self.duels[n].mutual = true;
                }
            }
        }
    }

    /// Two who do not face each other do not stand in one place either.
    fn keep_apart(&mut self) {
        for i in 0..SEATS {
            for t in i + 1..SEATS {
                let stands = |k: usize| self.alive(k) && !self.held(k) && !self.actors[k].airborne() && !self.actors[k].downed();
                let d = self.gap(t, i);
                if self.target(i) == Some(t) || self.target(t) == Some(i) || !stands(i) || !stands(t) || d.length() >= ROOM {
                    continue;
                }
                let push = d.normalize_or(Vec3::Z) * (ROOM - d.length()) * 0.25;
                for (k, push) in [(i, push), (t, -push)] {
                    let mut to = self.actors[k].position + push;
                    // (never over the edge)
                    if let Some(y) = self.arena.constrain(self.actors[k].position, &mut to) {
                        (self.actors[k].position, self.actors[k].elevation) = (to, y);
                    }
                }
            }
        }
    }

    /// Who was beaten falls by itself; a throw is seen to its end first, unless it went over the edge.
    fn drop_beaten(&mut self) {
        for i in 0..SEATS {
            if let Some((ticks, toward)) = self.beaten[i] {
                self.beaten[i] = Some((ticks + 1, toward));
                self.actors[i].settle(toward, self.ring_out[i].then_some(ticks), &self.arena);
                continue;
            }
            let duel = self.duel_of(i).map(|(n, k)| (n, self.duels[n].seats[1 - k]));
            if self.alive(i) || duel.is_some_and(|(n, _)| (self.duels[n].pair.is_some() || self.duels[n].freeze > 0) && !self.ring_out[i]) {
                continue;
            }
            let toward = duel.map_or(Vec3::X, |(_, t)| self.gap(i, t).normalize_or(Vec3::X));
            if let Some((n, t)) = duel
                && self.duels[n].pair.take().is_some()
            {
                for k in [i, t] {
                    self.actors[k].set(Action::Recover);
                    self.actors[k].paired = None;
                }
            }
            self.leave(i);
            self.beaten[i] = Some((0, toward));
        }
    }

    /// The screen's right eases to the line those left stand along.
    fn turn_screen(&mut self) {
        let left: Vec<Vec3> = (0..SEATS).filter(|&i| self.alive(i)).map(|i| self.actors[i].position).collect();
        let mid = left.iter().sum::<Vec3>() / left.len().max(1) as f32;
        let (mut across, mut both, mut all) = (0., 0., 1e-3_f32);
        for d in left.iter().map(|p| *p - mid) {
            across += d.x * d.x - d.z * d.z;
            both += 2. * d.x * d.z;
            all += d.x * d.x + d.z * d.z;
        }
        // (four in a square have no such line)
        let clear = (across * across + both * both).sqrt() / all;
        let angle = f32::atan2(both, across) / 2.;
        let axis = Vec3::new(angle.cos(), 0., angle.sin());
        let axis = if axis.dot(self.right) < 0. { -axis } else { axis };
        self.right = (self.right + (axis - self.right) * 0.04 * clear).normalize_or(self.right);
        for d in &mut self.duels {
            // (with some play, or two in line with the camera would change sides at every step)
            if d.right.dot(self.right) < -0.3 {
                d.right = -d.right;
            }
        }
    }

    fn judge(&mut self) {
        let teams = |on: &dyn Fn(usize) -> bool| (0..SEATS).filter(|&t| (0..SEATS).any(|i| self.rule.team(i) == t && on(i))).collect::<Vec<_>>();
        let left = teams(&|i| self.alive(i));
        let winner = if left.len() <= 1 {
            left.first().copied()
        } else if self.time >= LIMIT {
            let life = |t: usize| (0..SEATS).filter(|&i| self.rule.team(i) == t).map(|i| self.actors[i].life).sum::<i32>();
            let best = left.iter().map(|&t| life(t)).max();
            let mut best = left.iter().filter(|&&t| Some(life(t)) == best);
            best.next().filter(|_| best.next().is_none()).copied()
        } else {
            return;
        };
        if let Some(w) = winner {
            self.wins[w] += 1;
        }
        self.result = Some(winner.unwrap_or(SEATS));
    }

    /// After a round: everybody comes to rest, then the next one.
    fn finish(&mut self) {
        self.finished = self.finished.saturating_add(1);
        if self.finished > HOLD + 1 {
            if !self.match_over() {
                self.round = self.round.saturating_add(1);
                self.actors.iter_mut().for_each(Actor::advance_style);
                self.reset();
            }
            return;
        }
        for n in 0..self.duels.len() {
            let [i, t] = self.duels[n].seats;
            if self.duels[n].freeze > 0 {
                self.duels[n].freeze -= 1;
                continue;
            }
            if self.duels[n].pair.is_some() {
                let mut f = self.fight(&self.duels[n]);
                f.result = self.result;
                f.advance_pair(Default::default());
                self.duels[n].pair = f.pair;
                [self.actors[i], self.actors[t]] = f.actors;
                continue;
            }
            let toward = self.gap(i, t).normalize_or(Vec3::X);
            for (k, toward) in [(i, toward), (t, -toward)] {
                if self.alive(k) && self.duel_of(k).is_some_and(|(at, _)| at == n) {
                    self.actors[k].settle(toward, None, &self.arena);
                }
            }
        }
        self.drop_beaten();
    }
}

impl Fight {
    /// A tick of the two in a melee, which counts the time and judges.
    fn duel(&mut self, input: [Pad; 2]) {
        if self.stopped(input) {
            return;
        }
        self.right = self.screen_right();
        if self.pair.is_some() {
            self.advance_pair(input);
        } else {
            self.exchange(input);
        }
        self.wear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begun(rule: Rule, cpu: bool, stage: usize) -> Result<Melee> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let mut m = Melee::new(&root, [0, 2, 5, 11], stage, rule, [cpu; SEATS], 6)?;
        for _ in 0..CALL {
            m.step(Default::default());
        }
        Ok(m)
    }
    fn place(m: &mut Melee, at: [(f32, f32); SEATS]) {
        for (p, (x, z)) in m.actors.iter_mut().zip(at) {
            p.position = Vec3::new(x, p.position.y, z);
        }
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_fighter_turns_on_the_nearest_enemy_and_never_on_its_partner() -> Result<()> {
        for (rule, expected) in [(Rule::Teams, 3), (Rule::Free, 1)] {
            let mut m = begun(rule, false, 20)?;
            place(&mut m, [(0., 0.), (0., -0.9), (2.5, 0.), (1.5, 0.)]);
            m.step(Default::default());
            assert_eq!(m.target(0), Some(expected), "{rule:?}");
            // everybody faces one enemy, in one duel each
            for i in 0..SEATS {
                assert!(m.target(i).is_some_and(|t| m.enemies(i, t)));
                assert_eq!(m.duels.iter().filter(|d| d.seats[0] == i || d.mutual && d.seats[1] == i).count(), 1);
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn target_turns_to_the_next_enemy_and_stays_on_it() -> Result<()> {
        let aim = |on: bool| {
            let mut pads = [Pad::default(); SEATS];
            pads[0].buttons = if on { TARGET } else { 0 };
            pads
        };
        for (rule, order) in [(Rule::Teams, [2, 3, 2]), (Rule::Free, [2, 3, 1])] {
            let mut m = begun(rule, false, 20)?;
            // (the nearest: 3 for a team, 1 for one alone)
            place(&mut m, [(0., 0.), (0., -0.9), (2.5, 0.), (1.5, 0.)]);
            m.step(aim(false));
            for expected in order {
                // (held, it chooses once)
                for _ in 0..5 {
                    m.step(aim(true));
                }
                for _ in 0..30 {
                    m.step(aim(false));
                }
                assert_eq!((m.target(0), m.locks[0]), (Some(expected), Some(expected)), "{rule:?}");
                assert!(m.actors[0].action.free() && m.locks[1..] == [None; 3], "no move reads it");
            }
            // (one who is out is let go)
            let out = m.target(0).unwrap();
            m.actors[out].life = 0;
            for _ in 0..60 {
                m.step(aim(false));
            }
            assert!(m.locks[0].is_none() && m.target(0).is_some_and(|t| t != out && m.enemies(0, t)));
        }
        Ok(())
    }

    /// Two blows in the same tick: both wound, and the heavier one's reaction is seen, whichever seat gave it.
    #[test]
    #[ignore = "requires OK_SC2"]
    fn the_heavier_of_two_blows_says_how_one_reacts() -> Result<()> {
        let play = |by: [bool; 2], swapped: bool| -> Result<_> {
            let mut m = begun(Rule::Teams, false, 20)?;
            place(&mut m, [(0.8, 0.), (-0.8, 0.), (0., 0.), (-1.2, 3.)]);
            for (i, t) in [(0, 2), (1, 2), (2, 1)] {
                m.face(i, t);
            }
            for (i, yaw) in [(0, -1.), (1, 1.), (2, -1.)] {
                m.actors[i].yaw = yaw * std::f32::consts::FRAC_PI_2;
            }
            m.actors[2].action = Action::Repelled;
            for i in (0..2).filter(|&i| by[i]) {
                let heavy = (i == 0) != swapped;
                let p = &m.actors[i];
                let row = p.style.strikes.iter().enumerate().filter(|(_, s)| s.damage > 0 && s.aloft.is_empty() && s.blow.accepts(&m.actors[2]));
                let id = if heavy { row.max_by_key(|(_, s)| s.damage) } else { row.min_by_key(|(_, s)| s.damage) }.unwrap().0;
                let start = p.style.strikes[id].start;
                m.actors[i].set(Action::Strike(id));
                m.actors[i].frame = start - 1;
            }
            for _ in 0..30 {
                m.step(Default::default());
                if m.actors[2].life < LIFE {
                    return Ok((LIFE - m.actors[2].life, m.actors[2].response.row, m.time));
                }
            }
            anyhow::bail!("no blow landed: {by:?} {swapped}")
        };
        for swapped in [false, true] {
            let [one, other, both] = [play([true, false], swapped)?, play([false, true], swapped)?, play([true, true], swapped)?];
            println!("{one:?} {other:?} {both:?}");
            assert_eq!(one.2, other.2, "the same tick");
            assert_eq!(both.0, one.0 + other.0);
            assert_eq!(both.1, if one.0 > other.0 { one.1 } else { other.1 });
        }
        Ok(())
    }

    /// Whoever is struck from behind while busy with another is hurt once and turns on the striker.
    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_blow_from_behind_lands_through_a_guard() -> Result<()> {
        let mut m = begun(Rule::Teams, false, 20)?;
        place(&mut m, [(1.1, 0.), (-1.2, 0.), (0., 0.), (-1.2, 2.)]);
        m.face(1, 2);
        m.face(2, 1);
        m.face(0, 2);
        m.actors[0].yaw = -std::f32::consts::FRAC_PI_2;
        m.actors[2].yaw = -std::f32::consts::FRAC_PI_2;
        // (busy, so that it keeps its target)
        m.actors[2].action = Action::Repelled;
        let mut hits = 0;
        for t in 0..40 {
            let mut pads = [Pad::default(); SEATS];
            pads[0].buttons = u8::from(t == 0);
            m.step(pads);
            hits += usize::from(m.impacts[2].as_ref().is_some_and(|h| h.age == 0 && !h.guarded && !h.deflected));
            if hits == 1 && m.impacts[2].as_ref().is_some_and(|h| h.age == 0) {
                assert_eq!((m.target(2), m.target(0), m.target(1)), (Some(0), Some(2), Some(2)));
            }
        }
        assert_eq!(hits, 1);
        assert!(m.actors[2].life < LIFE && m.actors[1].life == LIFE && m.actors[0].life == LIFE);
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_round_goes_to_the_last_team_and_the_match_to_two_rounds() -> Result<()> {
        let mut m = begun(Rule::Teams, false, 20)?;
        for round in 1..=2 {
            assert_eq!(m.round, round);
            m.actors[2].life = 0;
            for _ in 0..60 {
                m.step(Default::default());
            }
            assert_eq!(m.result, None, "one of the two is left");
            assert!(m.actors[2].downed() && m.target(0) == Some(3), "beaten, it lies; nobody faces it");
            m.ring_out[3] = true;
            m.actors[3].life = 0;
            m.step(Default::default());
            assert_eq!((m.result, m.wins[0]), (Some(0), round));
            for _ in 0..HOLD + 1 {
                assert_eq!(m.over(), None);
                m.step(Default::default());
            }
            assert!(m.actors[3].fall_distance > 5. || round == 1);
            for _ in 0..=CALL {
                m.step(Default::default());
            }
        }
        assert_eq!(m.over(), Some(0));
        Ok(())
    }

    /// The computer's fighters to the end, twice the same, in every arena; nobody stays in a throw or off the floor.
    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_match_of_four_plays_to_its_end_in_every_arena() -> Result<()> {
        std::thread::scope(|s| {
            let all: Vec<_> = STAGES.chunks(STAGES.len().div_ceil(6)).map(|stages| s.spawn(|| stages.iter().try_for_each(|&stage| plays(stage)))).collect();
            all.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| anyhow::bail!("failed")))
        })
    }
    fn plays(stage: usize) -> Result<()> {
        let rule = if stage.is_multiple_of(4) { Rule::Teams } else { Rule::Free };
        let play = || -> Result<Vec<u64>> {
            let mut m = begun(rule, true, stage)?;
            assert!((0..SEATS).all(|i| m.floor_height(m.actors[i].position).is_some()), "{stage}: off the floor");
            let (mut sums, mut held, mut outside, mut blows, mut outs) = (Vec::new(), [0; SEATS], 0, 0, 0);
            while m.over().is_none() && sums.len() < 30_000 {
                let before = m.duels.iter().filter(|d| d.mutual).map(|d| d.seats).collect::<Vec<_>>();
                let was = m.ring_out;
                m.step(Default::default());
                sums.push(m.checksum(0));
                outs += (0..SEATS).filter(|&i| m.ring_out[i] && !was[i]).count();
                for i in 0..SEATS {
                    let p = &m.actors[i];
                    assert!(p.position.is_finite() && p.position.length() < 40., "{stage}: {i} at {}", p.position);
                    if m.impacts[i].as_ref().is_some_and(|h| h.age == 0) {
                        blows += 1;
                        outside += usize::from(!before.iter().any(|s| s.contains(&i)));
                    }
                    held[i] = if matches!(p.action, Action::Thrown | Action::Throwing) { held[i] + 1 } else { 0 };
                    assert!(held[i] < 900, "{stage}: {i} stays in a throw");
                    assert!(held[i] == 0 || m.held(i), "{stage}: {i} in a throw with nobody");
                    assert!(
                        m.result.is_some() || !m.alive(i) || m.target(i).is_some_and(|t| m.enemies(i, t)),
                        "{stage}: {i} faces nobody: {:?} {:?} {:?}",
                        m.target(i),
                        m.actors.iter().map(|a| (a.action, a.life, a.response.row)).collect::<Vec<_>>(),
                        m.beaten
                    );
                }
            }
            println!("{stage} {rule:?}: {} ticks, round {}, wins {:?}, {blows} blows, {outside} from outside, {outs} out", sums.len(), m.round, m.wins);
            assert!(m.over().is_some(), "{stage} does not end");
            Ok(sums)
        };
        assert!(play()? == play()?, "{stage}: the same match twice");
        Ok(())
    }

    /// Two and three computers online, the seats nobody has played by each of them alike.
    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_match_stays_the_same_on_every_computer() -> Result<()> {
        for rule in [Rule::Teams, Rule::Free] {
            let mut m = begun(rule, true, 20)?;
            m.brains[..3].fill(None);
            let start = m.checksum(0);
            let end = ok_pak_party::testing::alike(m, 3, 1800, |m| m.checksum(0), &|m, pads| {
                let mut all = [Pad::default(); SEATS];
                all[..3].copy_from_slice(pads);
                m.step(all);
            });
            assert_ne!(end.checksum(0), start);
        }
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        ok_pak_party::testing::alike(Fight::on_stage(&root, [0, 11], 20)?, 2, 1800, |f| f.checksum(0), &|f, pads| f.step([pads[0], pads[1]]));
        Ok(())
    }
}
