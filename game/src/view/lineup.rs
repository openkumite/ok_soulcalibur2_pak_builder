//! The fighters of the select screens and the VS screen, before their pictures (`docs/soulcalibur2.md`).
use super::super::{board::decode, gpu::SdkMesh, menu};
use super::*;
use crate::rules::data::{Animation, Frame, Style};
use ok_soulcalibur2_converter::model::Model;
use std::{
    collections::{btree_map::Entry, BTreeMap},
    f32::consts::FRAC_PI_2,
};

struct Stand {
    actor: Actor,
    player: Player<Sdk>,
    /// Waiting, then chosen, then chosen for longer.
    stances: [Animation; 3],
    /// The middle of the chosen one's head over the feet.
    head: Vec3,
    /// How they stand on the VS screen, and the head's place then.
    square: (Frame, Vec3),
}
impl Stand {
    fn new(root: &Path, r: &Sdk, who: (usize, usize)) -> Result<Self> {
        let mut actor = Actor::new(root, who.0, 0, 0)?;
        let mut player = Player::load(r, root, &actor, who.1)?;
        let stances = Style::select(root, who.0)?;
        (actor.position, actor.yaw) = (Vec3::ZERO, 0.);
        actor.paired = Some(stances[2].sample(0));
        let head = player.pose(r, &actor, &[], Source::Guest(0, None))?.head;
        let square = square(Style::select(root, UPRIGHT)?[2].sample(0), &player.body.model)?;
        actor.paired = Some(square.clone());
        let square = (square, player.pose(r, &actor, &[], Source::Guest(0, None))?.head);
        Ok(Self { stances, player, actor, head, square })
    }
    fn place(&mut self, r: &Sdk, scene: &mut Camera, at: Vec3, yaw: f32, frame: Frame, tick: usize) -> Result<()> {
        self.actor.position = at;
        self.actor.yaw = yaw;
        self.actor.paired = Some(frame);
        self.player.pose(r, &self.actor, &[], Source::Guest(tick as u32, None))?;
        let mut meshes = Vec::new();
        self.player.meshes(&mut meshes);
        scene.meshes.extend(meshes.iter().map(|m| m.id()));
        Ok(())
    }
}
/// Where a joint's bones are, without their place.
fn turned(frame: &Frame, model: &Model, joint: usize) -> Result<Quat> {
    let bones = frame.matrices(model, Mat4::IDENTITY)?;
    Ok(bones.get(joint).context("missing joint")?.to_scale_rotation_translation().1)
}
/// Turns a joint to `to`; what hangs on it goes along.
fn turn_to(frame: &mut Frame, model: &Model, joint: usize, to: Quat) -> Result<()> {
    let parent = model.joints.get(joint).and_then(|j| j.parent).context("missing joint")?;
    let q = (turned(frame, model, parent)?.inverse() * to).normalize();
    *frame.pose.joints.get_mut(joint).context("missing joint")? = Some(q);
    Ok(())
}
/// The neck and the head turn about the upright, half each.
fn look(frame: &mut Frame, model: &Model, by: f32) -> Result<()> {
    for joint in [2, 3] {
        let q = Quat::from_rotation_y(by * 0.5) * turned(frame, model, joint)?;
        turn_to(frame, model, joint, q)?;
    }
    Ok(())
}
/// A stance made square to the viewer, with hanging arms, as the VS screen has it. Each bone lies along its X.
fn square(mut frame: Frame, model: &Model) -> Result<Frame> {
    let across = {
        let bones = frame.matrices(model, Mat4::IDENTITY)?;
        let at = |i: usize| bones.get(i).map(|b| b.w_axis.truncate()).context("missing joint");
        (at(8)? - at(4)?).normalize_or_zero()
    };
    let level = Quat::from_rotation_y(across.z.atan2(across.x));
    const BONES: [(usize, Vec3); 11] = [
        (1, Vec3::Y),
        (2, Vec3::Y),
        (3, Vec3::new(0., -0.2, 1.)),
        (4, Vec3::new(-1., 0.05, -0.1)),
        (5, Vec3::new(-0.35, -1., 0.)),
        (6, Vec3::new(-0.1, -1., 0.15)),
        (7, Vec3::new(0., -1., 0.2)),
        (8, Vec3::new(1., 0.05, -0.1)),
        (9, Vec3::new(0.35, -1., 0.)),
        (10, Vec3::new(0.1, -1., 0.15)),
        (11, Vec3::new(0., -1., 0.2)),
    ];
    for (joint, along) in BONES {
        let q = if joint == 1 { level } else { Quat::IDENTITY } * turned(&frame, model, joint)?;
        let q = Quat::from_rotation_arc((q * Vec3::X).normalize(), along.normalize()) * q;
        turn_to(&mut frame, model, joint, q)?;
    }
    Ok(frame)
}
struct Seat {
    who: (usize, usize),
    since: usize,
    chosen: Option<usize>,
    /// Loaded once the cursor rested here.
    stand: Option<Stand>,
}
/// A fighter's weapon to choose, by itself.
struct Arm {
    who: (usize, usize),
    since: usize,
    shown: Option<(Object<Sdk>, Vec<Mat4>)>,
}
impl Arm {
    fn load(root: &Path, r: &Sdk, (fighter, item): (usize, usize)) -> Result<(Object<Sdk>, Vec<Mat4>)> {
        let object = Object::actor(r, root, ok_soulcalibur2_converter::fighter_slot(fighter) + 16 + item, true)?;
        let bones = hung(fighter, &object.model)?;
        let points = object.model.pose(&bones)?;
        let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), (p, _)| (a.min(*p), b.max(*p)));
        let middle = Mat4::from_translation(-(low + high) * 0.5);
        Ok((object, bones.into_iter().map(|b| middle * b).collect()))
    }
}
/// The bones of a weapon that hangs by itself. The models have all parts lying in one place along X, the blade ahead.
/// (Measured by eye on stills of each fighter's: the program's own places are not known.)
fn hung(fighter: usize, model: &Model) -> Result<Vec<Mat4>> {
    const MITSURUGI: usize = 0;
    const MAXI: usize = 3;
    const IVY: usize = 6;
    const TALIM: usize = 14;
    const SOPHITIA: usize = 5;
    const CASSANDRA: usize = 15;
    const LIZARDMAN: usize = 20;
    const NECRID: usize = 16;
    let rest = model::world(&model.joints)?;
    let part = |name: &str| name.strip_prefix("BUKI_").and_then(|n| n.parse::<usize>().ok()).map(|n| n - 1);
    let count = model.joints.iter().filter(|j| part(&j.name).is_some()).count();
    // The point is up, or down with these.
    let up = Mat4::from_rotation_z(if matches!(fighter, MITSURUGI | IVY | TALIM) { -FRAC_PI_2 } else { FRAC_PI_2 });
    let mut moved: Vec<Mat4> = Vec::new();
    for (i, joint) in model.joints.iter().enumerate() {
        let from = rest[i].w_axis.truncate();
        let own = match part(&joint.name) {
            None => joint.parent.map_or(up, |p| moved[p]),
            // The two rods hang from their chain.
            Some(n) if fighter == MAXI => Mat4::from_rotation_z(if n == 0 { 0.25 } else { -0.25 } - FRAC_PI_2) * Mat4::from_translation(-from),
            // The blade's pieces hang in a bow.
            Some(0) if fighter == IVY => Mat4::from_rotation_z(-0.68) * up,
            Some(_) if fighter == IVY => moved[i - 1] * Mat4::from_translation(from) * Mat4::from_rotation_z(0.17) * Mat4::from_translation(-from),
            Some(_) if fighter == NECRID => up,
            // The others side by side; a shield stands upright beside its sword.
            Some(n) => {
                let turned = if n == 1 && matches!(fighter, SOPHITIA | CASSANDRA | LIZARDMAN) { Mat4::from_translation(Vec3::Y * 0.4) } else { up };
                Mat4::from_translation(Vec3::X * 0.32 * if count < 2 { 0. } else { n as f32 / (count - 1) as f32 - 0.5 }) * turned
            }
        };
        moved.push(own);
    }
    Ok(moved.into_iter().zip(rest).map(|(m, r)| m * r).collect())
}
/// How far a weapon leans, and the ticks it takes to turn around.
const LEAN: f32 = 0.28;
const TURN: f32 = 240.;
#[derive(Default)]
pub struct Lineup {
    seats: [Option<Seat>; 2],
    arms: [Option<Arm>; 2],
    /// The flames by their picture and side, in this color.
    flames: BTreeMap<(usize, bool), SdkMesh>,
    color: [u8; 3],
    /// The VS screen's picture, the part of it before the fighters and the shade between.
    versus: Option<(usize, [SdkMesh; 3])>,
}
/// Whose chosen stance is nearest to it: Raphael's.
const UPRIGHT: usize = 6;
const FOV: f32 = 0.3;
/// The height of the board's 448 in metres: where the fighters stand, for the chosen ones' faces, and on the VS screen.
const BOARD: f32 = 2.07;
const CLOSE: f32 = 0.83;
const FACE_OFF: f32 = 0.86;
/// The board's 640 across 448 are 4:3.
const WIDE: f32 = 448. * 4. / 3. / 640.;
const MIDDLE: f32 = 0.92;
/// The ticks a fighter comes as a white shape, and those to come near.
const WHITE: usize = 14;
const NEAR: f32 = 20.;

/// Where the board's point is, on the plane where the board is `high` metres.
fn at(x: f32, y: f32, high: f32) -> Vec3 {
    let tan = (FOV * 0.5).tan();
    Vec3::new((x - 320.) * WIDE * high / 448., MIDDLE + (224. - y) * high / 448., (BOARD - high) * 0.5 / tan)
}
/// A picture's triangles on such a plane: board points with their texels' place and color.
fn plane(r: &Sdk, ([w, h], rgba): ([u32; 2], &[u8]), surface: Surface, high: f32, points: &[([f32; 2], [f32; 2], [f32; 4])]) -> SdkMesh {
    let vertices: Vec<_> = points.iter().map(|&([x, y], uv, color)| Vertex { pos: at(x, y, high).to_array(), uv, color, material: [1.; 4], normal: [0., 0., 1., 0.] }).collect();
    let indices: Vec<u32> = (0..points.len() as u32 / 4).flat_map(|q| [0, 2, 1, 0, 3, 2].map(|i| q * 4 + i)).collect();
    r.mesh((w, h, rgba, Filter::Smooth), surface, false, &vertices, &indices)
}
fn camera(r: &Sdk) -> Camera {
    // The board is as high as the window, or 4:3 across it.
    let tan = (FOV * 0.5).tan();
    let far = BOARD * 0.5 / tan;
    let fov = ((4. / 3. / r.aspect).max(1.) * tan).atan() * 2.;
    let mut scene = Camera::new([0., MIDDLE, far], [0., MIDDLE, 0.], fov);
    scene.clip = [1., far + 4.];
    scene.background = Some([0; 3]);
    scene
}
fn light(scene: &mut Camera, bright: f32) {
    scene.ambient = [0.5 * bright; 3];
    scene.lights[0] = kumite_sdk::scene::Light { color: [0.8 * bright; 3], toward: Vec3::new(-0.4, 0.6, 0.7).normalize().to_array() };
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Lineup {
    /// Whom a seat points at, and whether that is chosen.
    pub fn point(&mut self, seat: usize, who: Option<(usize, usize)>, chosen: bool, tick: usize) {
        if self.seats[seat].as_ref().map(|s| s.who) != who {
            self.seats[seat] = who.map(|who| Seat { who, since: tick, chosen: None, stand: None });
        }
        if let Some(s) = &mut self.seats[seat] {
            s.chosen = chosen.then(|| s.chosen.unwrap_or(tick));
        }
    }
    /// The weapon a seat is choosing: the fighter and its place in their list.
    pub fn arm(&mut self, seat: usize, who: Option<(usize, usize)>, tick: usize) {
        if self.arms[seat].as_ref().map(|a| a.who) != who {
            self.arms[seat] = who.map(|who| Arm { who, since: tick, shown: None });
        }
    }
    /// The select screens, in a mode's color.
    pub fn scene(&mut self, root: &Path, r: &Sdk, tick: usize, color: [u8; 3]) -> Result<Camera> {
        let mut scene = camera(r);
        light(&mut scene, 1.);
        if self.color != color {
            self.flames.clear();
            self.color = color;
        }
        for right in [false, true] {
            let index = menu::flame(tick, right);
            let mesh = match self.flames.entry((index, right)) {
                Entry::Occupied(mesh) => mesh.into_mut(),
                Entry::Vacant(place) => {
                    let (size, rgba) = decode(root, 10, 0, index)?;
                    let [red, green, blue] = color.map(|v| f32::from(v) / 128.);
                    let mut points = Vec::new();
                    // They go on, mirrored, to the sides of a wide window.
                    for i in 0..4 {
                        let x = if right { 384. + 256. * i as f32 } else { -256. * i as f32 };
                        let flip = (i % 2 == 1) == right;
                        for (x, y, u, v) in [(x, 0., 0., 0.), (x + 256., 0., 1., 0.), (x + 256., 448., 1., 1.), (x, 448., 0., 1.)] {
                            points.push(([x, y], [if flip { 1. - u } else { u }, v], [red, green, blue, 1.]));
                        }
                    }
                    place.insert(plane(r, (size, &rgba), Surface::Translucent, BOARD + 0.6, &points))
                }
            };
            scene.meshes.push(mesh.id());
        }
        for (seat, s) in self.seats.iter_mut().enumerate() {
            let Some(s) = s else { continue };
            let age = tick.saturating_sub(s.since);
            if age < WHITE && s.chosen.is_none() {
                continue;
            }
            let stand = match &mut s.stand {
                Some(stand) => stand,
                None => s.stand.insert(Stand::new(root, r, s.who)?),
            };
            let far = at([100., 540.][seat], 0., BOARD).with_y(0.);
            let near = at([122., 523.][seat], 215., CLOSE) - stand.head;
            let (place, clip, time) = match s.chosen.map(|c| tick.saturating_sub(c)) {
                None => (far, 0, age),
                Some(t) => {
                    let first = stand.stances[1].ticks;
                    let (clip, time) = if t < first { (1, t) } else { (2, t - first) };
                    (far.lerp(near, smooth(t as f32 / NEAR)), clip, time)
                }
            };
            let clip = &stand.stances[clip];
            let frame = clip.sample(time % clip.ticks.max(1));
            stand.place(r, &mut scene, place, 0., frame, time)?;
        }
        for (seat, arm) in self.arms.iter_mut().enumerate() {
            let Some(arm) = arm else { continue };
            if arm.shown.is_none() {
                arm.shown = Some(Arm::load(root, r, arm.who)?);
            }
            let Some((object, bones)) = &mut arm.shown else { continue };
            let turn = tick.saturating_sub(arm.since) as f32 * std::f32::consts::TAU / TURN;
            let place = Mat4::from_translation(at([96., 544.][seat], 160., BOARD)) * Mat4::from_rotation_y(turn) * Mat4::from_rotation_z(-LEAN);
            let bones: Vec<Mat4> = bones.iter().map(|b| place * *b).collect();
            object.place(r, &bones, 1.)?;
            let mut meshes = Vec::new();
            object.meshes(&mut meshes);
            scene.meshes.extend(meshes.iter().map(|m| m.id()));
        }
        Ok(scene)
    }
    /// The VS screen of a record's picture, `age` ticks old.
    pub fn versus(&mut self, root: &Path, r: &Sdk, record: usize, age: usize) -> Result<Camera> {
        let mut scene = camera(r);
        light(&mut scene, 0.3 + 0.7 * smooth((age as f32 - 20.) / 30.));
        if self.versus.as_ref().is_none_or(|v| v.0 != record) {
            let (size, rgba) = decode(root, record, 0, 0)?;
            let (mut back, mut front, mut shade) = (Vec::new(), Vec::new(), Vec::new());
            let white = [1.; 4];
            // It goes on, mirrored, to the sides of a wide window.
            for flip in [0., -640., 640.] {
                let across = |x: f32| if flip == 0. { x } else { flip + 640. - x };
                let quad = |out: &mut Vec<_>, corners: [([f32; 2], [f32; 4]); 4]| {
                    let mut corners = corners.map(|([x, y], color)| ([across(x), y], [x / 640., y / 448.], color));
                    if flip != 0. {
                        corners.reverse();
                    }
                    out.extend(corners);
                };
                quad(&mut back, [[0., 0.], [640., 0.], [640., 448.], [0., 448.]].map(|p| (p, white)));
                quad(&mut front, [[0., 368.], [320., 305.], [320., 448.], [0., 448.]].map(|p| (p, white)));
                quad(&mut front, [[320., 305.], [640., 368.], [640., 448.], [320., 448.]].map(|p| (p, white)));
                // The shade along that edge: above it 48, below it 16.
                const EDGE: [(f32, f32, f32); 5] = [(0., 368., 1.), (230., 323., 0.81), (320., 305., 0.), (410., 323., 0.81), (640., 368., 1.)];
                for e in EDGE.windows(2) {
                    let ((x, y, a), (right, low, b)) = (e[0], e[1]);
                    let black = |alpha: f32| [0., 0., 0., alpha];
                    for (above, below) in [(-48., 0.), (0., 16.)] {
                        let dark = |alpha: f32, off: f32| black(if off == 0. { alpha } else { 0. });
                        quad(&mut shade, [([x, y + above], dark(a, above)), ([right, low + above], dark(b, above)), ([right, low + below], dark(b, below)), ([x, y + below], dark(a, below))]);
                    }
                }
            }
            let picture = (size, rgba.as_slice());
            let planes =
                [plane(r, picture, Surface::Translucent, BOARD + 0.6, &back), plane(r, picture, Surface::Translucent, 0.45, &front), plane(r, ([1, 1], &[255; 4]), Surface::Translucent, 0.44, &shade)];
            self.versus = Some((record, planes));
        }
        let planes = self.versus.as_ref().map(|v| v.1.each_ref().map(|m| m.id())).unwrap_or_default();
        scene.meshes.push(planes[0]);
        for (seat, s) in self.seats.iter_mut().enumerate() {
            let Some(s) = s else { continue };
            let stand = match &mut s.stand {
                Some(stand) => stand,
                None => s.stand.insert(Stand::new(root, r, s.who)?),
            };
            // They look at the viewer in the dark, then at each other. The tall stand a little higher.
            let turn = [1., -1.][seat] * smooth((age as f32 - 15.) / 35.);
            let (mut frame, head) = stand.square.clone();
            look(&mut frame, &stand.player.body.model, 0.75 * turn)?;
            let high = 205. - 156. * (head.y - 1.4);
            let yaw = 0.5 * turn;
            stand.player.weapon = None;
            stand.place(r, &mut scene, at([112., 528.][seat], high, FACE_OFF) - Quat::from_rotation_y(yaw) * head, yaw, frame, age)?;
        }
        scene.meshes.extend(&planes[1..]);
        Ok(scene)
    }
    /// The picture of a coming fighter's shape, and how white it is, 0 to 1.
    pub fn white(&self, seat: usize, tick: usize) -> Option<(usize, f32)> {
        let s = self.seats[seat].as_ref().filter(|s| s.chosen.is_none())?;
        let white = 1. - (tick.saturating_sub(s.since) as f32 / WHITE as f32 - 1.).clamp(0., 1.);
        (white > 0.).then(|| (menu::shape(s.who.0, s.who.1), white))
    }
}
