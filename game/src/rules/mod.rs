//! Local Soulcalibur II simulation driven by PS2 motions and command records.
mod arms;
mod charge;
mod checksum;
mod collision;
mod commands;
mod cpu;
mod finish;
mod grapple;
mod ground;
pub mod hands;
pub mod master;
mod maxi;
pub mod melee;
mod movement;
pub mod practice;
mod reaction;
mod routes;
#[cfg(test)]
mod soak;
mod taunt;
use commands::{Input, GUARD};
use data::Level;
pub mod arena;
pub mod data;
mod deflect;
pub mod feet;
pub mod guest;
pub mod route;
pub mod series;
use anyhow::Result;
use data::{Animation, Frame, Style};
use glam::{Mat4, Quat, Vec3};
use ok_pak_common::input::Pad;
use std::{path::Path, sync::Arc};
/// Selectable stage records from the US PS2 resource archive.
pub const STAGES: &[usize] = &[
    246, 20, 34, 48, 62, 76, 90, 104, 118, 132, 146, 160, 174, 181, 194, 201, 214, 221, 228, 235, 253, 260, 267, 274, 281, 288, 295, 302, 309, 316, 328, 335, 342, 349, 356, 363, 370, 377, 384, 398, 0,
];
pub const LIFE: i32 = 240;
/// The ticks "BATTLE" and "FIGHT!!" take before anybody can move, and those a round's result is shown.
pub const CALL: usize = 122;
pub const HOLD: usize = 180;
pub const LIMIT: usize = 60 * 50;

/// Where a match starts in an arena: the first fighter's side in turns from the arena's X towards its Z, and the middle
/// (`0x3f71b0`). The others start on the side of -X around the arena's own middle.
fn start(stage: usize) -> (f32, Vec3) {
    let (turns, x, z) = match stage {
        20 => (0., -1.5, -2.),
        34 => (0.5, 0., 2.),
        48 => (1. / 3., 0., 0.),
        62 => (0., 0., -2.),
        76 => (0.5, 0., 1.),
        104 => (0.5, 0., -1.),
        132 => (0., 1., 4.),
        118 | 160 | 174 | 194..=281 | 309 | 328 | 342..=363 => (0., 0., 0.),
        // Not the program's: along the length of the bridges.
        370 | 398 => (0.75, 0., 0.),
        _ => (0.5, 0., 0.),
    };
    (turns, Vec3::new(x, 0., z))
}
/// The match's place: its middle is the origin and the first fighter stands on the side of -X. The same rigid transform
/// serves rendering and collision.
pub fn stage_position(stage: usize, point: Vec3) -> Vec3 {
    stage_direction(stage, point - start(stage).1)
}

/// Rotate an arena-space vector without applying the floor translation.
pub fn stage_direction(stage: usize, v: Vec3) -> Vec3 {
    let (sin, cos) = match start(stage).0 {
        0. => (0., 1.),
        0.75 => (-1., 0.),
        0.5 => (0., -1.),
        turns => (turns * std::f32::consts::TAU).sin_cos(),
    };
    Vec3::new(-cos * v.x - sin * v.z, v.y, sin * v.x - cos * v.z)
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Action {
    Idle,
    Advance,
    Retreat,
    Step(u8),
    Guard,
    Crouch,
    Strike(usize),
    Jump(usize),
    Reach(usize),
    Charge,
    Throwing,
    Recover,
    Thrown,
    Repel,
    Parry,
    Repelled,
    Parried,
    Hurt,
    Down,
    GetUp,
}
#[derive(Clone, Copy, Hash)]
struct BufferedAttack {
    attack: usize,
    key: commands::Key,
    age: u8,
}
#[derive(Clone)]
pub struct Actor {
    pub fall_distance: f32,
    pub slot: usize,
    pub style: Arc<Style>,
    other_styles: std::collections::VecDeque<Arc<Style>>,
    pub action: Action,
    pub frame: usize,
    pub life: i32,
    pub position: Vec3,
    pub elevation: f32,
    pub yaw: f32,
    /// Recent blade or kicking foot poses, in simulation ticks rather than rendered frames.
    pub swing: std::collections::VecDeque<[Vec3; 2]>,
    prev: Option<Frame>,
    pub paired: Option<Frame>,
    landed: bool,
    response: reaction::ResponseState,
    travel: movement::Travel,
    input: Input,
    follow: Option<routes::Link>,
    stance_follow: Option<routes::Link>,
    /// The frame a motion was entered on, which blends from there.
    entered: usize,
    queue: Option<BufferedAttack>,
    charge: charge::Charge,
    charge_broken: bool,
    arms: arms::Arms,
    /// The life a weapon has given or taken, in sixtieths.
    owed: i32,
    taunts: taunt::Taunts,
}
impl Actor {
    pub fn world(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.position + Vec3::Y * (self.elevation + self.style.rest_lift - self.fall_distance))
    }

    pub fn new(root: &Path, slot: usize, seed: usize, weapon: usize) -> Result<Self> {
        // Neither mimic owns a standard attack bank. Cycle matching weapons
        // and commands together. The original random selection is unresolved.
        let mut other_styles = std::collections::VecDeque::new();
        let style = if matches!(slot, 18 | 19) {
            for advance in [7, 13] {
                other_styles.push_back(Arc::new(Style::for_body(root, (seed + advance) % 18, slot)?));
            }
            Style::for_body(root, seed % 18, slot)?
        } else {
            Style::equipped(root, slot, slot, weapon)?
        };
        Ok(Self {
            slot,
            style: Arc::new(style),
            fall_distance: 0.,
            other_styles,
            action: Action::Idle,
            frame: 0,
            life: LIFE,
            position: Vec3::ZERO,
            elevation: 0.,
            yaw: 0.,
            swing: Default::default(),
            prev: None,
            paired: None,
            landed: false,
            response: Default::default(),
            travel: Default::default(),
            input: Input::default(),
            follow: None,
            stance_follow: None,
            entered: 0,
            queue: None,
            charge: Default::default(),
            charge_broken: false,
            arms: arms::Arms::load(root, slot, weapon)?,
            owed: 0,
            taunts: Default::default(),
        })
    }
    fn advance_style(&mut self) {
        if let Some(next) = self.other_styles.pop_front() {
            self.other_styles.push_back(std::mem::replace(&mut self.style, next));
        }
    }
    fn clip(&self) -> &Animation {
        match self.action {
            Action::Idle => &self.style.idle,
            Action::Advance => &self.style.forward,
            Action::Retreat => &self.style.back,
            Action::Step(row) => self.style.movement.clip(row),
            Action::Guard => &self.style.guard,
            Action::Crouch => &self.style.crouch,
            Action::Strike(i) => &self.style.strikes[i].clip,
            Action::Hurt | Action::Down | Action::GetUp => self.response.row.and_then(|id| self.style.reactions.clip(id)).unwrap_or(&self.style.impact),
            Action::Jump(i) => &self.style.jump[i],
            Action::Reach(i) => &self.style.throws[i].reach,
            Action::Throwing | Action::Thrown | Action::Recover => &self.style.idle,
            Action::Charge => &self.style.charge,
            Action::Repel => &self.style.defense[0],
            Action::Parry => &self.style.defense[1],
            Action::Repelled => &self.style.defense[2],
            Action::Parried => &self.style.defense[3],
        }
    }
    pub fn pose(&self) -> Frame {
        self.pose_at(self.frame)
    }
    fn pose_at(&self, tick: usize) -> Frame {
        if let Some(frame) = &self.paired {
            return match &self.prev {
                Some(prev) if tick < grapple::HOLD_TICKS => prev.blend(frame, (tick + 1) as f32 / grapple::HOLD_TICKS as f32),
                _ => frame.clone(),
            };
        }
        let clip = self.clip();
        let mut f =
            if self.action.travel().is_some() { clip.sample_at(self.travel.sample()) } else { clip.sample(if self.action == Action::Down { clip.ticks - 1 } else { tick.min(clip.ticks - 1) }) };
        // The program turns the body and weapon without steering root
        // travel. A continuation can reuse this clip but has its own program.
        if let Action::Strike(i) = self.action
            && let Some(turn) = &self.style.strikes[i].turn
        {
            f.pose.yaw += turn.yaw(self.clip().clock.position(tick) / 100);
        }
        if self.response.height > 0. {
            f.pose.root.y = self.response.height;
            self.fold(&mut f);
        }
        // (a leap cut short still has to come down)
        let high = |prev: &Frame| self.action == Action::Hurt && self.response.row.is_none() && prev.pose.root.y > 1.25;
        let blend = if self.action == Action::Recover || self.prev.as_ref().is_some_and(high) { 14 } else { 5 };
        if let Some(prev) = &self.prev
            && let Some(age) = tick.checked_sub(self.entered).filter(|&age| age < blend)
        {
            let mut mixed = prev.blend(&f, (age + 1) as f32 / blend as f32);
            // (half way between two poses a leg can point through the floor neither touches)
            let sunk = |f: &Frame| f.lowest(&self.style.rig).min(0.);
            let low = sunk(&mixed);
            if low < 0. {
                // (but who gets up has the hips no higher than either)
                let rises = self.action == Action::GetUp;
                let top = if rises { prev.pose.root.y.max(f.pose.root.y).max(mixed.pose.root.y) } else { f32::MAX };
                let may = if rises { 0. } else { sunk(prev).min(sunk(&f)) };
                mixed.pose.root.y = (mixed.pose.root.y + (may - low).max(0.)).min(top);
            }
            mixed
        } else {
            f
        }
    }
    /// What the fight and nothing else decides, to draw from.
    fn lot(&self) -> u32 {
        [self.position.x.to_bits(), self.position.z.to_bits(), self.yaw.to_bits(), self.life as u32].iter().fold(0, |h: u32, v| (h ^ v).wrapping_mul(0x0100_0193).rotate_left(13))
    }
    fn set(&mut self, action: Action) {
        let action = match self.style.taunt {
            Some((taunt, poses)) if action == Action::Strike(taunt) => Action::Strike(self.taunts.pose(self.lot(), &poses)),
            _ => action,
        };
        self.entered = 0;
        if self.action == action {
            return;
        }
        self.prev = Some(self.pose());
        self.response = Default::default();
        self.frame = 0;
        self.action = action;
        self.travel = Default::default();
        self.follow = None;
        self.stance_follow = None;
        self.charge_broken = false;
        if action == Action::Hurt {
            self.queue = None;
        }
        self.swing.clear();
        self.landed = false;
    }
    /// The heading has changed at once; the body follows within the blend.
    fn turned_from(&mut self, (yaw, action): (f32, Action)) {
        use std::f32::consts::{PI, TAU};
        let turn = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        if self.action == action {
            if turn.abs() > 0.6 {
                let mut prev = self.pose();
                prev.pose.yaw += turn;
                self.prev = Some(prev);
                self.entered = self.frame;
            }
        } else if let Some(prev) = &mut self.prev {
            prev.pose.yaw += turn;
        }
    }
    fn sample_swing(&mut self) {
        if let Action::Strike(i) = self.action {
            let hit = &self.style.strikes[i];
            if self.frame == 0 {
                self.swing.clear();
            }
            if (hit.start.saturating_sub(5)..hit.end + 3).contains(&self.frame)
                && let Some(segment) = collision::trail(self, hit.mask)
            {
                if self.swing.len() == 5 {
                    self.swing.pop_front();
                }
                self.swing.push_back(segment);
                return;
            }
        }
        self.swing.clear();
    }
    /// From the grip to the point of the drawn weapon.
    pub fn blade(&self) -> Option<[Vec3; 2]> {
        collision::trail(self, 0x00f0_0000)
    }
    fn active(&self) -> Option<usize> {
        if let Action::Strike(i) = self.action {
            let hit = &self.style.strikes[i];
            if hit.damage > 0 && !self.landed && (hit.start..=hit.end).contains(&self.frame) {
                return Some(i);
            }
        }
        None
    }
    #[cfg(test)]
    fn step(&mut self, input: Pad, direction: Vec3, distance: u16) {
        self.step_relative(input, direction, distance, direction.x, false);
    }
    fn face(&mut self, direction: Vec3) {
        let yaw = direction.x.atan2(direction.z);
        if let Some(last) = &mut self.prev {
            last.pose.yaw += self.yaw - yaw;
        }
        self.yaw = yaw;
    }
    fn step_relative(&mut self, input: Pad, direction: Vec3, distance: u16, screen: f32, target_down: bool) {
        let key = self.input.read(input, screen).or_else(|| {
            let k = self.input.motion_entry()?;
            self.style.commands.resolve(k).map(|_| k)
        });
        let walking = (i32::from(input.right) - i32::from(input.left)) as f32 * screen.signum();
        let sidestep = (i32::from(input.down) - i32::from(input.up)) as f32;
        let guard = input.buttons & 8 != 0;
        if self.queue.is_some_and(|q| q.age > 7) {
            self.queue = None;
        }
        if let Some(q) = &mut self.queue {
            q.age += 1
        }
        self.frame += 1;
        self.charge.wane();
        if self.action == Action::Charge {
            if self.gather(key) || key.is_some_and(|k| k.buttons == 7) {
                return;
            }
        } else if key.is_some_and(|k| k.buttons == 7) && (self.action.free() || matches!(self.action, Action::Strike(_)) && self.frame <= 4) {
            // (three buttons seldom go down in one tick: the first one's attack gives way)
            self.begin_charge();
            return;
        }
        if key.is_some_and(|k| self.ground_attack(k)) {
            return;
        }
        if self.step_response(input) {
            return;
        }
        if target_down
            && self.frame == 1
            && let Action::Strike(i) = self.action
            && let Some(entry) = self.style.floor_entries.iter().find(|m| m.from == Some(self.style.strikes[i].row))
        {
            self.set(Action::Strike(entry.attack));
            self.frame = 1;
        }
        if let Action::Strike(i) = self.action {
            if self.style.owner == maxi::STYLE {
                self.buffer_loop_input(i, key, distance);
            }
            let hit = &self.style.strikes[i];
            if self.follow.is_none() {
                self.follow = hit.links.iter().find(|l| l.contact.is_none_or(|needed| needed == self.landed) && l.matches(self.frame, key, &self.input, distance)).copied();
                if self.follow.is_some() {
                    self.queue = None;
                }
            }
            if hit.damage == 0 && key.is_some_and(|k| k.buttons == GUARD) && self.follow.is_none() && (hit.next.is_some() || !hit.links.is_empty()) {
                self.set(Action::Guard);
                self.queue = None;
            }
        }
        if let Action::Reach(i) = self.action
            && let Some(link) = self.style.throws[i].release
            && link.matches(self.frame, key, &self.input, distance)
        {
            let at = self.frame;
            self.set(Action::Reach(link.row));
            self.frame = at.min(self.clip().ticks - 1);
        }
        if let Action::Jump(i) = self.action {
            if self.frame <= 23
                && let Some(k) = key
                && (k.buttons & 7).count_ones() == 1
            {
                let key = commands::Key { direction: [8, 9, 7][i], buttons: k.buttons & 7, motion: if self.frame >= 8 { commands::Motion::LateJump } else { commands::Motion::Standing } };
                if let Some(id) = self.style.commands.resolve(key) {
                    let tick = self.frame;
                    self.set(Action::Strike(id));
                    self.frame = tick.min(self.style.strikes[id].duration - 1);
                }
            }
        } else if let Some(key) = key {
            let free = self.action.free();
            // A style-specific guard motion can take precedence over a
            // parry. Voldo's turning B+G also has a separate entry clip
            // that must finish before the reach starts.
            let special = if free && key.buttons & GUARD != 0 {
                self.style.commands.0.iter().find_map(|&(k, id)| {
                    if k != key {
                        return None;
                    }
                    let rear = matches!(self.style.strikes[id].next, Some(Action::Reach(_))) && (Quat::from_rotation_y(-self.yaw) * direction).z < 0.;
                    // A directional command grab can begin with a
                    // damaging strike. Check it before the generic reach.
                    (rear || k.direction != 5 && matches!(k.buttons, 9 | 10) || matches!(k.motion, commands::Motion::QuarterBack | commands::Motion::QuarterForward)).then_some(id)
                })
            } else {
                None
            };
            if let Some(id) = special {
                self.set(Action::Strike(id));
                self.queue = None;
            } else if key.buttons == GUARD && key.direction >= 7 && free {
                self.set(Action::Jump(match key.direction {
                    9 => 1,
                    7 => 2,
                    _ => 0,
                }));
                self.queue = None;
            } else if let Some(kind) = grapple::Throw::resolve(&self.style.throws, key)
                && free
            {
                self.set(Action::Reach(kind));
                self.queue = None;
            } else if key.buttons == GUARD && matches!(key.direction, 4 | 6) && free {
                self.set(if key.direction == 6 { Action::Repel } else { Action::Parry });
                self.queue = None;
            } else if self.follow.is_none()
                && let Some(i) = self.style.commands.resolve(key)
            {
                self.queue = Some(BufferedAttack { attack: i, key, age: 0 });
            }
        }
        if let Some(link) = self.follow
            && self.frame >= link.switch
        {
            // Carry the motion frame across a release, not the time spent
            // holding the slower version of the move.
            let at = if link.carry { self.clip().clock.position(self.frame) / 100 } else { link.enter };
            if link.grab {
                self.set(Action::Reach(link.row));
                self.frame = at.min(self.clip().ticks - 1);
            } else {
                let track = self.landed && !link.carry && matches!(self.action, Action::Strike(i) if self.style.strikes[i].motion != self.style.strikes[link.row].motion);
                let pending = self.stance_follow.take();
                let dest = self.release_on_entry(link.row, distance);
                self.set(Action::Strike(dest));
                self.follow = pending;
                if track {
                    self.face(direction);
                }
                self.frame = self.clip().clock.elapsed(at).min(self.style.strikes[dest].duration - 1);
                // (the same motion simply goes on)
                if !link.carry {
                    self.entered = self.frame;
                }
            }
        } else if let Action::Strike(i) = self.action
            && self.frame >= self.style.strikes[i].duration
            && let Some(next) = self.style.strikes[i].next
        {
            if next == Action::Down {
                self.start_prone(1);
                return;
            }
            self.set(next);
            if matches!(next, Action::Reach(_)) {
                self.face(direction);
            }
            self.frame = 0;
        }
        let locked = match self.action {
            Action::Strike(i) => {
                let hit = &self.style.strikes[i];
                let can_interrupt = self.landed && self.queue.is_some() && self.follow.is_none() && hit.next.is_none();
                self.frame < if can_interrupt { hit.recover_at } else { hit.duration }
            }
            Action::Hurt | Action::Jump(_) | Action::Reach(_) => self.frame < self.clip().ticks,
            Action::Repel | Action::Parry => self.frame < self.clip().ticks.clamp(14, 36),
            Action::Recover => self.frame < 14,
            Action::Repelled => self.frame < 16,
            Action::Parried => self.frame < 23,
            _ => false,
        };
        if !locked {
            let before = (self.yaw, self.action);
            let facing = Quat::from_rotation_y(-self.yaw) * direction;
            // A strike buffered during a pass must turn through its motion.
            // Snapping the heading first would play an ordinary front attack.
            if facing.z < 0.
                && let Some(q) = &mut self.queue
                && matches!(q.key.buttons, 1 | 2 | 4)
            {
                let index = usize::from(facing.x < 0.) * 6 + q.key.buttons.trailing_zeros() as usize * 2 + usize::from(q.key.direction > 3);
                q.attack = self.style.turned[index];
            } else if self.action == Action::Idle && self.queue.is_none() && !guard && walking == 0. && sidestep == 0. {
                // An idle target cannot spin instantly through a sidestep.
                // Nightmare's low stance launcher can reach the flank.
                let turn = 1.5_f32.to_radians();
                self.yaw += facing.x.atan2(facing.z).clamp(-turn, turn);
            } else {
                self.yaw = direction.x.atan2(direction.z);
            }
            let next = if guard && (self.queue.is_none() || key.is_none_or(|k| k.buttons & 7 == 0)) {
                if input.down {
                    Action::Crouch
                } else {
                    Action::Guard
                }
            } else if let Some(q) = self.queue.take() {
                let floor = self.style.floor_entries.iter().find(|m| target_down && m.from.is_none() && q.key.direction == 2 && q.key.buttons == m.buttons);
                Action::Strike(floor.map_or(q.attack, |m| m.attack))
            } else {
                self.locomotion(direction, screen, distance);
                self.turned_from(before);
                return;
            };
            if matches!(next, Action::Strike(_)) && next == self.action {
                self.frame = 0;
                self.landed = false;
            }
            self.set(next);
            self.turned_from(before);
            // A direction pressed with the opening chord is already
            // released on the next tick in a one-frame Practice input.
            if let Action::Strike(i) = next {
                self.follow = self.style.strikes[i].links.iter().find(|l| l.matches_opening(&self.input, distance)).copied();
            }
            if !matches!(next, Action::Strike(_)) && self.frame >= self.clip().ticks {
                self.frame = 0
            }
        }
        if let Action::Strike(id) = self.action
            && let Some(orbit) = &self.style.strikes[id].orbit
            && orbit.contains(&(self.clip().clock.position(self.frame) / 100))
        {
            self.yaw = direction.x.atan2(direction.z);
        }
        let motion = self.clip().displacement(self.frame);
        // A committed strike follows the heading used by its pose. Steering
        // root motion at the target every tick erases off-axis passes such
        // as Xianghua's forward+B+K and leaves the blade on the wrong side.
        let direction = if matches!(self.action, Action::Strike(_)) { Vec3::new(self.yaw.sin(), 0., self.yaw.cos()) } else { direction };
        let side = Vec3::new(direction.z, 0., -direction.x);
        if matches!(self.action, Action::Strike(_) | Action::Jump(_) | Action::Reach(_)) {
            self.position += direction * motion.z.clamp(-0.3, 0.3) + side * motion.x.clamp(-0.3, 0.3);
        }
    }
}

// None means an attack passes overhead. An unsuccessful Guard Impact has
// recovery, not the protection of a held guard.
fn defense(action: Action, frame: usize, level: Level) -> Option<(bool, bool)> {
    let guard = match action {
        Action::Guard => level != Level::Low,
        Action::Crouch => match level {
            Level::High => return None,
            Level::Mid => false,
            _ => true,
        },
        Action::Repel if frame <= 8 && matches!(level, Level::High | Level::Mid) => return Some((true, true)),
        Action::Parry if frame <= 10 && matches!(level, Level::Mid | Level::Low) => return Some((true, true)),
        _ => false,
    };
    Some((guard, false))
}

/// Snapshot before knockback. Keep one event per defender so a trade
/// produces two contacts, even if a renderer skips the active tick.
#[derive(Clone)]
pub struct Impact {
    pub contact: Option<Vec3>,
    pub pose: Frame,
    pub world: Mat4,
    pub toward_attacker: Vec3,
    pub level: data::Level,
    pub damage: i32,
    pub guarded: bool,
    pub deflected: bool,
    pub age: u8,
}
impl Impact {
    pub const TICKS: u8 = 30;
}

/// Clones are rollback checkpoints. Motion banks and collision meshes are shared.
#[derive(Clone)]
pub struct Fight {
    pub actors: [Actor; 2],
    pub time: usize,
    pub freeze: u8,
    pub impacts: [Option<Impact>; 2],
    pub result: Option<usize>,
    pub wins: [u8; 2],
    pub target_wins: u8,
    /// A full gauge.
    pub life: i32,
    /// The life each came with to a bout of one round, which begins with it again after a draw.
    pub brought: Option<[i32; 2]>,
    /// Any blow that wounds beats.
    pub sudden: bool,
    /// The ticks of a round.
    pub limit: usize,
    pub round: u8,
    pub training: bool,
    pub mission: Option<master::Challenge>,
    pub last_damage: i32,
    pub last_percent: u8,
    pub combo_damage: i32,
    /// Practice: the opponent never guards; a hit that starts a combo counts as a counter.
    pub open: bool,
    pub counter: bool,
    pub finished: usize,
    /// Each round is called, and the ticks left of it.
    pub call: bool,
    pub opening: usize,
    arena: Arc<arena::Arena>,
    pub ring_out: [bool; 2],
    right: Vec3,
    shoe_contact: bool,
    opponents: cpu::Opponents,
    pair: Option<grapple::Pair>,
    /// Whose blows and grabs can reach the other (`melee.rs`: not a bystander's).
    reaches: [bool; 2],
}
impl Fight {
    pub fn match_over(&self) -> bool {
        self.wins.contains(&self.target_wins)
    }
    pub fn load(root: &Path, picks: [usize; 2]) -> Result<Self> {
        Self::on_stage(root, picks, STAGES[0])
    }
    pub fn on_stage(root: &Path, picks: [usize; 2], stage: usize) -> Result<Self> {
        Self::equipped(root, picks, stage, [0, 0])
    }
    pub fn equipped(root: &Path, picks: [usize; 2], stage: usize, weapons: [usize; 2]) -> Result<Self> {
        anyhow::ensure!(STAGES.contains(&stage), "unknown arena record");
        let actors = [Actor::new(root, picks[0], stage + picks[1] % 18, weapons[0])?, Actor::new(root, picks[1], stage + 3 + picks[0] % 18, weapons[1])?];
        let mut this = Self::from_actors(actors, Arc::new(arena::Arena::load(root, stage)?));
        this.reset();
        Ok(this)
    }
    fn from_actors(actors: [Actor; 2], arena: Arc<arena::Arena>) -> Self {
        Self {
            actors,
            time: 0,
            freeze: 0,
            impacts: [None, None],
            result: None,
            wins: [0; 2],
            target_wins: 2,
            sudden: false,
            life: LIFE,
            brought: None,
            limit: LIMIT,
            round: 1,
            training: false,
            mission: None,
            last_damage: 0,
            last_percent: 100,
            combo_damage: 0,
            open: false,
            counter: false,
            finished: 0,
            call: false,
            opening: 0,
            arena,
            ring_out: [false; 2],
            right: Vec3::X,
            shoe_contact: false,
            pair: None,
            opponents: Default::default(),
            reaches: [true; 2],
        }
    }
    pub fn sight(&self, from: Vec3, to: Vec3) -> f32 {
        self.arena.sight(from, to)
    }
    /// How far walls reach into the picture, as `Arena::hidden` says.
    pub fn hidden(&self, target: Vec3, side: Vec3, distance: f32, fighters: &[Vec3], room: f32) -> f32 {
        self.arena.hidden(target, side, distance, fighters, room)
    }
    /// How far to turn the camera about `target` for no wall to hide a fighter.
    pub fn swing(&self, target: Vec3, side: Vec3, distance: f32, fighters: &[Vec3]) -> f32 {
        self.arena.swing(target, side, distance, fighters)
    }
    /// `to`, unless a wall is between it and `from`.
    pub fn before_wall(&self, from: Vec3, mut to: Vec3) -> Vec3 {
        self.arena.constrain(from, &mut to);
        to
    }
    pub fn floor_height(&self, point: Vec3) -> Option<f32> {
        self.arena.height(point)
    }
    /// A cutscene uses the same wall segments as combat, but stepping
    /// off the platform during root motion must not trigger a ring-out.
    pub fn presentation_ground(&self, actor: &Actor, shift: Vec3) -> Vec3 {
        let start = actor.position;
        let mut end = start + shift;
        self.arena.block_walls(start, &mut end);
        if let Some(y) = self.arena.height(end) {
            return end + Vec3::Y * y;
        }
        let mut valid = start;
        let mut y = actor.elevation;
        for _ in 0..10 {
            let mid = valid.lerp(end, 0.5);
            if let Some(h) = self.arena.height(mid) {
                valid = mid;
                y = h
            } else {
                end = mid
            }
        }
        valid + Vec3::Y * y
    }
    pub fn reset(&mut self) {
        self.reset_cpu();
        self.time = 0;
        self.last_damage = 0;
        self.last_percent = 100;
        self.combo_damage = 0;
        self.impacts = [None, None];
        self.result = None;
        self.freeze = 0;
        self.finished = 0;
        self.opening = if self.call { CALL } else { 0 };
        self.pair = None;
        self.ring_out = [false; 2];
        self.shoe_contact = false;
        self.right = Vec3::X;
        let spacing = self.arena.start_x();
        for (i, p) in self.actors.iter_mut().enumerate() {
            p.position = Vec3::X * if i == 0 { -spacing } else { spacing };
            p.elevation = self.arena.height(p.position).unwrap_or(0.);
            p.yaw = if i == 0 { 1. } else { -1. } * std::f32::consts::FRAC_PI_2;
            p.life = self.brought.map_or(self.life, |b| b[i]);
            p.owed = 0;
            p.fall_distance = 0.;
            p.action = Action::Idle;
            p.frame = 0;
            p.paired = None;
            p.response = Default::default();
            p.prev = None;
            p.swing.clear();
            p.taunts = Default::default();
            p.charge = Default::default();
            p.charge_broken = false;
            p.input = Input::default();
            p.travel = Default::default();
            p.follow = None;
            p.stance_follow = None;
            p.queue = None;
            p.landed = false;
        }
    }
    /// Set up a close-range practice drill on the same floor as the start.
    pub fn practice_distance(&mut self, distance: f32) -> Result<()> {
        anyhow::ensure!(self.training && self.time == 0 && (0.65..=6.).contains(&distance), "expected a practice start distance from 0.65 to 6 metres");
        let x = Vec3::X * distance * 0.5;
        let positions = [-x, x];
        let heights = positions.map(|p| self.arena.height(p));
        let [Some(left), Some(right)] = heights else { anyhow::bail!("practice start outside arena") };
        for ((actor, position), elevation) in self.actors.iter_mut().zip(positions).zip([left, right]) {
            actor.position = position;
            actor.elevation = elevation;
        }
        Ok(())
    }
    pub fn time_limit(&self) -> usize {
        self.mission.as_ref().map_or(self.limit, |rule| rule.limit)
    }
    pub fn step(&mut self, input: [Pad; 2]) {
        // Tick through hit stop and the post-KO hold. Pause skips step entirely.
        for slot in &mut self.impacts {
            if let Some(hit) = slot {
                hit.age += 1;
                if hit.age >= Impact::TICKS {
                    *slot = None;
                }
            }
        }
        if self.result.is_some() {
            self.finished = self.finished.saturating_add(1);
            self.finish_motion();
            if self.finished == HOLD + 2 && !self.match_over() {
                self.round = self.round.saturating_add(1);
                for p in &mut self.actors {
                    p.advance_style();
                }
                self.reset()
            }
            return;
        }
        if self.opening > 0 {
            self.opening -= 1;
            for p in &mut self.actors {
                p.frame = (p.frame + 1) % p.style.idle.ticks;
            }
            return;
        }
        if self.stopped(input) {
            return;
        }
        if self.mission.as_mut().and_then(|m| m.lesson.as_mut()).is_some_and(master::Lesson::speak) {
            return;
        }
        self.right = self.screen_right();
        self.time += 1;
        let mut mission = self.mission.take();
        let mut input = input;
        if let Some(rule) = &mut mission {
            rule.before(self, &mut input);
        }
        if self.pair.is_some() {
            self.advance_pair(input);
        } else {
            self.exchange(input);
        }
        if let Some(rule) = &mut mission {
            rule.after(self);
        }
        self.mission = mission;
        self.finish_tick();
    }
    /// A tick of hit stop, if there is one.
    fn stopped(&mut self, input: [Pad; 2]) -> bool {
        if self.freeze == 0 {
            return false;
        }
        if self.pair.is_none() {
            let facing = self.facing_sign();
            for (i, actor) in self.actors.iter_mut().enumerate() {
                actor.input.during_stop(input[i], if i == 0 { facing } else { -facing });
            }
        }
        self.freeze -= 1;
        true
    }
    fn exchange(&mut self, input: [Pad; 2]) {
        let previous = self.actors.each_ref().map(|a| a.position);
        let active_next = self.actors.each_ref().map(|a| {
            if let Action::Reach(id) = a.action {
                return a.style.throws[id].active.contains(&(a.frame + 1));
            }
            let Action::Strike(id) = a.action else { return false };
            let hit = &a.style.strikes[id];
            hit.damage > 0 && !a.landed && (hit.start..=hit.end).contains(&(a.frame + 1))
        });
        let last: [_; 2] = std::array::from_fn(|i| if active_next.contains(&true) { collision::Pose::sample(&self.actors[i], active_next[i]) } else { None });
        let distance = (previous[0].distance(previous[1]) * 1000.) as u16;
        let direction = (self.actors[1].position - self.actors[0].position).try_normalize().unwrap_or(Vec3::X);
        let prone = self.actors.each_ref().map(Actor::downed);
        let screen = self.facing_sign();
        for (i, p) in self.actors.iter_mut().enumerate() {
            let axis = if i == 0 { direction } else { -direction };
            p.step_relative(input[i], axis, distance, if i == 0 { screen } else { -screen }, prone[1 - i]);
            // Resolve motion before sampling weapon, hurt and throw positions.
            let goal = p.position;
            self.arena.block_walls(previous[i], &mut p.position);
            p.wall_contact(p.position - goal);
        }
        let delta = self.actors[1].position - self.actors[0].position;
        let direction = delta.try_normalize().unwrap_or(direction);
        // During a frontal string the attacker keeps driving forward.
        // Pushing along the new line of centres each tick turns a small
        // lateral step into an orbit around the hit opponent.
        let push = self
            .actors
            .iter()
            .enumerate()
            .find_map(|(i, actor)| {
                if !matches!(actor.action, Action::Strike(_)) || self.actors[1 - i].action != Action::Hurt {
                    return None;
                }
                let axis = Vec3::new(actor.yaw.sin(), 0., actor.yaw.cos()) * if i == 0 { 1. } else { -1. };
                (axis.dot(direction) > 0.75).then_some(axis)
            })
            .unwrap_or(direction);
        let separate = self.reaches.contains(&true) && self.actors.iter().all(|p| !p.airborne() && !p.downed());
        let mut gap = if separate { (0.65 - delta.length()).max(0.) } else { 0. };
        // A foot passing low through an attack is not a planted shoe.
        // It must not move both roots before the weapon is sampled.
        if separate && delta.length_squared() < 1.65 * 1.65 && !self.actors.iter().any(|p| matches!(p.action, Action::Reach(_) | Action::Strike(_))) {
            // A forward run starts moving the stationary partner before
            // the hard body limit. Split the closing motion, allowing the
            // same wall solver to transfer any blocked part to the runner.
            if distance <= 1400 && self.actors.iter().any(|a| matches!(a.action, Action::Step(61..=63))) {
                let closing = (previous[0].distance(previous[1]) - delta.length()).max(0.);
                let pressure = (1.7 - delta.length()).clamp(0., 1.) * 0.4;
                gap = gap.max(closing * pressure);
            }
            let toes = self.actors.each_ref().map(feet::planted);
            gap = gap.max(feet::separation(&toes[0], &toes[1], direction));
        }
        self.shoe_contact = gap > 0.;
        if gap > 0. {
            let direction = push;
            gap /= push.dot(delta.normalize_or_zero()).max(0.75);
            let starts = self.actors.each_ref().map(|p| p.position);
            let mut moved = [0.; 2];
            for (i, actor) in self.actors.iter_mut().enumerate() {
                let away = if i == 0 { -direction } else { direction };
                actor.position += away * gap * 0.5;
                self.arena.block_walls(starts[i], &mut actor.position);
                moved[i] = (actor.position - starts[i]).dot(away);
            }
            // A pinned fighter cannot accept half the separation. Give the
            // unblocked partner the remainder before resolving contact.
            let remaining = gap - moved[0] - moved[1];
            if remaining > 0.00001 {
                let i = usize::from(moved[1] > moved[0]);
                let p = &mut self.actors[i].position;
                *p += if i == 0 { -direction } else { direction } * remaining;
                self.arena.block_walls(starts[i], p);
            }
        }
        for p in &mut self.actors {
            p.sample_swing();
        }
        let mut contacts = [None, None];
        let mut passed = [false; 2];
        let clash = if self.reaches == [true; 2] { self.clash(&last) } else { None };
        if let Some(point) = clash {
            self.throw_off(point, direction);
        }
        for (i, p) in self.actors.iter().enumerate() {
            if let Some(id) = p.active().filter(|_| clash.is_none() && self.reaches[i]) {
                let hit = &p.style.strikes[id];
                let defender = &self.actors[1 - i];
                if !hit.blow.accepts(defender) {
                    continue;
                }
                let Some((guard, deflected)) = defense(defender.action, defender.frame, hit.level) else { continue };
                // (busy with another, a fighter wards off only what comes from before it)
                let sees = self.reaches[1 - i] || Vec3::new(defender.yaw.sin(), 0., defender.yaw.cos()).dot(p.position - defender.position) > 0.;
                let (guard, deflected) = (guard && sees, deflected && sees);
                let guard = guard && !(hit.breaks_guard && p.charge.level >= p.arms.mark);
                let drilled = self.training && i == 0;
                let guard = guard && !(drilled && self.open);
                // At the first active frame a falling target may already
                // have passed the weapon. The preceding windup cannot hit.
                // Continue to sweep between consecutive active samples.
                let first_air_sample = p.frame == hit.start && defender.airborne();
                let prev = if active_next[i] && p.frame > 0 && !first_air_sample { [last[i].as_ref(), last[1 - i].as_ref()] } else { [None, None] };
                let Some(point) = collision::contact(p, defender, hit.mask, prev) else { continue };
                let heading = Vec3::new(p.yaw.sin(), 0., p.yaw.cos());
                let turned = defender.turns(hit.swing, heading);
                if turned == Some(deflect::Turned::Past) {
                    passed[i] = true;
                    continue;
                }
                let deflected = deflected || turned.is_some();
                let guard = guard || turned.is_some();
                let forced = drilled && self.counter && defender.action != Action::Hurt && !defender.downed();
                let countered = forced || defender.counterable() || defender.aura().is_some() || p.arms.counters(&defender.arms);
                let (factor, counter) = match p.charge.blow() {
                    Some((factor, counter)) => (p.arms.charged(factor, p.charge.left()), counter || forced),
                    None => (if countered { arms::COUNTER } else { 1. }, countered),
                };
                contacts[i] = Some((
                    hit.blow,
                    counter,
                    Impact {
                        contact: Some(point),
                        pose: defender.pose(),
                        world: defender.world(),
                        toward_attacker: if i == 0 { -direction } else { direction },
                        level: hit.level,
                        damage: p.against(defender, hit.damage as f32 * factor),
                        guarded: guard,
                        deflected,
                        age: 0,
                    },
                ));
            }
        }
        let mut capture = None;
        for (p, passed) in self.actors.iter_mut().zip(passed) {
            p.landed |= passed;
        }
        let trade = contacts.iter().all(Option::is_some);
        for (i, contact) in contacts.into_iter().enumerate() {
            let Some((blow, counter, mut hit)) = contact else { continue };
            let attacker = &self.actors[i];
            let defender = &self.actors[1 - i];
            let heading = Vec3::new(attacker.yaw.sin(), 0., attacker.yaw.cos());
            // A circling strike changes sides after it commits to a heading.
            // Its impact comes from the final line between the two fighters.
            let orbit = matches!(attacker.action, Action::Strike(id) if attacker.style.strikes[id].orbit.is_some());
            let alignment = heading.dot(-hit.toward_attacker);
            let frontal = reaction::direction(defender.yaw, heading) == 0;
            let away = if !orbit && (alignment > 0.75 || (frontal && alignment > 0.5)) { heading } else { -hit.toward_attacker };
            let reaction::Damage { applied: damage, single, percent, remainder } = defender.damage_scale(hit.damage, away, hit.guarded || hit.deflected);
            hit.damage = damage;
            let guard = hit.guarded;
            self.actors[i].landed = true;
            if !self.actors[i].arms.keeps_charge() {
                self.actors[i].charge = Default::default();
            }
            if hit.deflected {
                let repel = self.actors[1 - i].action == Action::Repel;
                let attacker = &mut self.actors[i];
                attacker.set(Action::Hurt);
                attacker.position += hit.toward_attacker * if repel { 0.41 } else { 0.16 };
                // an attack that deflects by itself goes on
                if matches!(self.actors[1 - i].action, Action::Repel | Action::Parry) {
                    self.actors[1 - i].set(if repel { Action::Repelled } else { Action::Parried });
                }
                self.freeze = 6;
                self.impacts[1 - i] = Some(hit);
                continue;
            }
            if !trade
                && !guard
                && let Action::Strike(id) = self.actors[i].action
                && let Some(kind) = self.hit_throw(i, self.actors[i].style.strikes[id].row)
            {
                capture = Some((i, kind, damage));
            }
            let defender = &mut self.actors[1 - i];

            if !guard {
                if self.training && i == 0 {
                    self.last_damage = single;
                    self.last_percent = percent;
                    self.combo_damage = if defender.action == Action::Hurt { self.combo_damage.saturating_add(damage) } else { damage };
                }
                defender.life = if self.sudden && damage > 0 { 0 } else { (defender.life - damage).max(0) };
                self.share(i, damage);
            } else {
                let passes = self.actors[i].through(&self.actors[1 - i], damage);
                self.actors[1 - i].life = (self.actors[1 - i].life - passes).max(0);
            }
            let defender = &mut self.actors[1 - i];
            if capture.is_none() || defender.life == 0 {
                defender.receive(blow, away, -hit.toward_attacker, guard, counter);
                defender.carry_damage(remainder);
            }
            self.freeze = self.freeze.max(if guard { 3 } else { 5 });
            self.impacts[1 - i] = Some(hit);
        }
        for (i, p) in self.actors.iter_mut().enumerate() {
            match self.arena.constrain(previous[i], &mut p.position) {
                Some(height) => p.elevation = height,
                // Practice stops at an open edge. Healing here would erase
                // earlier hits while a juggle is still in progress.
                None if self.training => p.position = previous[i],
                None => {
                    self.ring_out[i] = true;
                    p.life = 0;
                }
            }
            if self.training && (p.life <= 0 || (self.time.is_multiple_of(240) && p.action == Action::Idle)) {
                p.life = LIFE;
            }
        }
        if let Some((i, kind, damage)) = capture
            && self.actors.iter().all(|p| p.life > 0)
        {
            // A capture can follow a launch or a grounded hit. Keep the
            // opening damage in the Practice total through the paired hits.
            let total = if self.training && i == 0 { self.combo_damage } else { damage };
            self.start_pair(i, kind, 0, total);
        } else {
            self.try_grab(input, &last);
        }
    }
    fn finish_tick(&mut self) {
        self.wear();
        if self.training && self.pair.is_none() {
            for actor in &mut self.actors {
                if actor.life == 0 {
                    actor.life = LIFE;
                }
            }
        }
        if !self.training && (self.time >= self.time_limit() || self.actors.iter().any(|p| p.life == 0)) {
            let winner = match self.actors[0].life.cmp(&self.actors[1].life) {
                std::cmp::Ordering::Greater => 0,
                std::cmp::Ordering::Less => 1,
                _ => 2,
            };
            if winner < 2 {
                self.wins[winner] += 1
            }
            self.result = Some(winner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_first_fighter_starts_at_the_left_in_every_arena() {
        // (read from the running game: arena, the first fighter's place, the other's side)
        for (stage, x, z, other) in [(48, -0.95, 1.645, (0.95, -1.645)), (62, 1.9, -2., (-1.9, -2.)), (76, -1.9, 1., (1.9, 1.)), (132, 2.9, 4., (-0.9, 4.)), (174, 1.9, 0., (-1.9, 0.))] {
            let first = stage_position(stage, Vec3::new(x, 0.5, z));
            assert!(first.abs_diff_eq(Vec3::new(-1.9, 0.5, 0.), 0.01), "{stage}: {first}");
            assert!(stage_position(stage, Vec3::new(other.0, 0., other.1)).abs_diff_eq(Vec3::X * 1.9, 0.01), "{stage}");
        }
        for &stage in STAGES {
            let v = Vec3::new(2., 0.5, -1.);
            assert!((stage_direction(stage, v).length() - v.length()).abs() < 1e-5);
            assert!(stage_direction(stage, Vec3::X).cross(stage_direction(stage, Vec3::Y)).abs_diff_eq(stage_direction(stage, Vec3::Z), 1e-5), "{stage} is not mirrored");
        }
    }
    #[test]
    #[ignore = "needs an exported US disc in OK_SC2"]
    fn practice_counts_unguarded_hits_and_clears_on_reset() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let mut fight = Fight::on_stage(&root, [0, 2], 20)?;
        fight.training = true;
        for guard in [true, false] {
            fight.reset();
            fight.practice_distance(1.)?;
            let mut seen = 0;
            for tick in 0..120 {
                let mut input = [Pad::default(), Pad::default()];
                input[0].buttons = if tick == 0 { 1 } else { 0 };
                if guard {
                    input[1].buttons = 8;
                }
                fight.step(input);
                if let Some(hit) = &fight.impacts[1] {
                    assert_eq!(hit.guarded, guard);
                    assert_eq!(hit.age, seen);
                    assert_eq!(hit.level, data::Level::High);
                    assert!(hit.toward_attacker.x < -0.99);
                    seen += 1;
                }
            }
            assert_eq!(seen, Impact::TICKS);
            assert!(fight.impacts.iter().all(Option::is_none));
            assert!(fight.actors[0].swing.is_empty());
            let expected = if guard { 0 } else { fight.actors[0].style.strikes[0].damage };
            assert_eq!(fight.last_damage, expected);
            assert_eq!(fight.combo_damage, expected);
            assert_eq!(fight.actors[1].life, LIFE - expected);
        }
        fight.reset();
        assert_eq!((fight.last_damage, fight.combo_damage), (0, 0));
        Ok(())
    }
    #[test]
    #[ignore = "needs an exported US disc in OK_SC2"]
    fn double_knockout_keeps_both_contacts_once_and_then_fades() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let mut fight = Fight::on_stage(&root, [0, 0], 20)?;
        assert!(fight.practice_distance(1.).is_err());
        for (actor, x) in fight.actors.iter_mut().zip([-0.55, 0.55]) {
            actor.position = Vec3::X * x;
            actor.life = 1;
            // (two like swings would clash, kicks do not)
            actor.action = Action::Strike(2);
        }
        for _ in 0..40 {
            fight.step(Default::default());
            if fight.result.is_some() {
                break;
            }
        }
        assert_eq!(fight.result, Some(2));
        for age in 0..Impact::TICKS {
            for hit in &fight.impacts {
                let hit = hit.as_ref().expect("both strikes connect");
                assert_eq!(hit.age, age);
                assert!(!hit.guarded);
            }
            fight.step(Default::default());
        }
        assert!(fight.impacts.iter().all(Option::is_none));
        fight.reset();
        assert!(fight.actors.iter().all(|p| p.swing.is_empty()));
        Ok(())
    }
    #[test]
    #[ignore = "needs an exported US disc in OK_SC2"]
    fn shrine_training_hits_match_us_disc() -> Result<()> {
        use data::Level::{High, Mid};
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let mut fight = Fight::on_stage(&root, [0, 2], 20)?;
        fight.training = true;
        assert!(fight.practice_distance(f32::NAN).is_err());
        assert!(fight.practice_distance(0.).is_err());
        for (i, (damage, level)) in [(13, High), (17, Mid), (14, High)].into_iter().enumerate() {
            fight.reset();
            fight.practice_distance(1.25)?;
            fight.actors[0].action = Action::Strike(i);
            for _ in 0..30 {
                fight.step(Default::default());
                if fight.impacts[1].is_some() {
                    break;
                }
            }
            let hit = fight.impacts[1].as_ref().expect("missing contact");
            assert_eq!((hit.damage, hit.level), (damage, level));
            assert_eq!(fight.last_damage, damage);
            assert!(fight.actors[0].swing.len() > 1);
            assert!(hit.contact.is_some());
            assert!(fight.actors[0].frame >= fight.actors[0].style.strikes[i].start);
            let point = hit.world.w_axis;
            assert_ne!(point, fight.actors[1].world().w_axis);
            for _ in 0..8 {
                fight.step(Default::default());
                assert_eq!(fight.impacts[1].as_ref().unwrap().world.w_axis, point);
            }
        }
        Ok(())
    }
    #[test]
    #[ignore = "needs an exported US disc in OK_SC2"]
    fn all_styles_step() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let names = data::roster(&root)?;
        assert_eq!(names.len(), 24);
        for (i, name) in names.iter().enumerate() {
            let mut fight = Fight::load(&root, [i, (i + 1) % 24])?;
            for _ in 0..1800 {
                let input = [fight.cpu(0), fight.cpu(1)];
                fight.step(input);
                for actor in &fight.actors {
                    let frame = actor.pose();
                    assert!(actor.position.is_finite() && frame.pose.root.is_finite());
                    if actor.action == Action::Idle {
                        assert!((0.3..1.8).contains(&frame.pose.root.y), "invalid idle height for {name}");
                    }
                    assert!(frame.pose.joints.iter().flatten().all(|q| q.is_normalized()));
                }
            }
            eprintln!("{name} {:?} {:?}", fight.wins, fight.actors.each_ref().map(|p| p.life));
            assert!(fight.wins != [0, 0] || fight.actors.iter().any(|p| p.life < LIFE), "{name}");
        }
        Ok(())
    }
}
