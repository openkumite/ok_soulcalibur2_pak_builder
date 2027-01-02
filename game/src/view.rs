//! Submit the PS2 draw packets to the shared renderer. Skin on the CPU for
//! now, since the costume rigs exceed the shader's joint palette.
use super::effects::Effects;
use super::gpu::{Gpu, Sdk};
use super::hair::Hair;
use super::light::{self, Lighting, Patch};
use super::lining::Lining;
use super::performance::{Framing, NUMBER};
use super::result::Lens;
use super::{Cut, Shot};
use crate::rules::{data::record, feet::Feet, hands::Hands, melee::Melee, Action, Actor, Fight, Impact};
use anyhow::{ensure, Context, Result};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use kumite_sdk::scene::{Filter, Scene as Camera, Shadow, Surface, Vertex};
use ok_pak_party::SEATS;
use ok_soulcalibur2_converter::{
    archive::sections,
    fighter_slot,
    model::{self, Blend, Model, Motion},
    texture, FIGHTER_IDS,
};
use std::path::Path;

mod lineup;
pub(super) use lineup::Lineup;

// Exclude the tiles themselves from the mirrored image. The top faces
// sit at 25 mm and have small variations across the bevels.
const SHRINE_REFLECTION_PLANE: f32 = 0.030;

// Keep the material separate from the texture. Characters can reuse an
// image on a solid panel, a masked edge, and a polished accessory.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Finish {
    strength: u8,
    focus: u8,
    skin: bool,
}
impl Finish {
    fn read(light: model::Lighting) -> Self {
        let a = light.ambient;
        let specular = light.specular.dot(Vec3::new(0.30, 0.59, 0.11)).clamp(0., 1.);
        // The costume packets do not name their materials. The exposed skin
        // pass uses warm ambient RGB, a broad lobe and low specular intensity.
        // Hair cards and metal reuse warm tones with much tighter highlights.
        let skin = a.x > a.y + 0.006 && a.y >= a.z && a.z > 0.01 && light.focus < 6. && specular < 0.4;
        let strength = if skin { 0.03 + 0.12 * specular } else { 0.025 + 0.81 * specular };
        let focus = if skin { 13. } else { (light.focus * 4.2).clamp(10., 84.) };
        Self { strength: (strength * 255.).round() as u8, focus: focus.round() as u8, skin }
    }
    fn response(self, solid: bool) -> [f32; 4] {
        [
            self.strength as f32 / 255.,
            self.focus as f32,
            if !solid {
                0.
            } else if self.skin {
                2.
            } else {
                1.
            },
            0.,
        ]
    }
}

/// Whether a face is level enough for a shadow to lie on it, and not far outside every ring.
fn level([a, b, c]: &[Vec3; 3]) -> bool {
    let n = (b - a).cross(c - a);
    n.y * n.y > 0.25 * n.length_squared() && [a, b, c].iter().any(|p| p.with_y(0.).length() < 60.)
}

struct Part<M> {
    mesh: M,
    lit: bool,
    /// How far its texture moves a second.
    flow: Option<Vec2>,
    remap: Vec<usize>,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}
struct Object<G: Gpu> {
    model: Model,
    lining: Lining,
    floor: Vec<Patch>,
    /// The solid faces a shadow can lie on, three corners each.
    ground: Vec<Vec3>,
    parts: Vec<Part<G::Mesh>>,
}
impl<G: Gpu> Object<G> {
    fn actor(r: &G, root: &Path, slot: usize, weapon: bool) -> Result<Self> {
        Self::read(r, &sections(&record(root, 4, slot)?), 4, slot, false, weapon)
    }
    fn read(r: &G, sections: &[&[u8]], group: usize, slot: usize, background: bool, weapon: bool) -> Result<Self> {
        let data = sections.first().context("missing model")?;
        let images = texture::textures(data)?;
        let mut model = model::read(data, &images)?;
        let mut points = model.pose(&model::world(&model.joints)?)?;
        if group == 4 {
            super::lining::turn_fur(&mut model, &mut points, |id| {
                let texels = images.iter().find(|t| t.index == id).map(|t| t.decode()).unwrap_or_default();
                let whole = texels.iter().skip(3).step_by(4).filter(|a| !(16..240).contains(*a)).count();
                whole * 400 < texels.len()
            });
        }
        let lining = if group == 4 { super::lining::part(&mut model, &points) } else { Lining::default() };
        if group == 3 {
            for (point, _) in &mut points {
                *point = crate::rules::stage_position(slot, *point);
            }
        }
        let mut batches: Vec<(_, Vec<u32>)> = Vec::new();
        for draw in &model.draws {
            // The platform and lava packets in the US hall model.
            if draw.material == 9 || (background && slot == 302 && matches!(draw.texture, Some(33..=37 | 42 | 43))) {
                continue;
            }
            let indices = &model.indices[draw.indices.clone()];
            let costume = group == 4 && !weapon;
            let alpha = draw.alpha;
            let finish = if costume { draw.lighting.map(Finish::read) } else { None };
            // (and a fighter's glows and shades: Necrid's weapon)
            let stage = (group == 3 || matches!(draw.blend, Some(Blend::Add | Blend::Take))).then_some((draw.blend, draw.flags, draw.motion));
            let key = (draw.texture, draw.material, alpha, finish, stage);
            let place = batches.iter().position(|b| b.0 == key).unwrap_or_else(|| {
                batches.push((key, Vec::new()));
                batches.len() - 1
            });
            let batch = &mut batches[place].1;
            if background && slot == 370 {
                // The variant's side walls stop at 12.5 m either way along
                // the bridge. Keep only packets extending past those ends.
                for face in indices.as_chunks::<3>().0 {
                    if face.iter().any(|&v| points[v as usize].0.x.abs() > 12.5) {
                        batch.extend_from_slice(face);
                    }
                }
            } else {
                batch.extend_from_slice(indices);
            }
        }
        let mut parts = Vec::new();
        let mut floor = Vec::new();
        let mut ground = Vec::new();
        let mut ids = vec![u32::MAX; points.len()];
        for ((image, material, alpha, finish, stage), mut indices) in batches {
            if indices.is_empty() {
                continue;
            }
            let mut remap = Vec::new();
            let mut vertices = Vec::new();
            let strength = if group == 3 { super::scenery::strength(slot, image, stage.and_then(|s| s.0)) } else { Vec4::ONE };
            for i in &mut indices {
                let id = *i as usize;
                if ids[id] == u32::MAX {
                    ids[id] = vertices.len() as u32;
                    remap.push(id);
                    let v = &model.vertices[id];
                    vertices.push(Vertex { pos: points[id].0.to_array(), uv: v.uv.to_array(), color: (v.color * strength).to_array(), ..Default::default() });
                }
                *i = ids[id];
            }
            for &i in &remap {
                ids[i] = u32::MAX;
            }
            let tex = image.and_then(|id| images.iter().find(|t| t.index == id));
            let mut pixels = tex.map(|t| t.decode());
            let layer = stage.zip(pixels.as_deref_mut()).and_then(|((blend, flags, motion), rgba)| super::scenery::layer(blend?, flags, motion, rgba, &vertices));
            let surface = match stage {
                Some((Some(Blend::Solid), ..)) if image.is_some() => model::Surface::Opaque,
                _ if layer.is_some() => model::Surface::Cutout,
                _ => model::packet_surface(group, slot, image, material, alpha, pixels.as_deref()),
            };
            if surface == model::Surface::Omit {
                continue;
            }
            // (a solid draw's alpha is its shine)
            let solid = surface == model::Surface::Opaque;
            let response = match (group, weapon, solid) {
                // Only the two polished tile sheets in the shrine. The
                // grout, steps and blue inlays retain their own finish.
                (3, _, _) if slot == 20 && matches!(image, Some(30 | 32)) => [0., 1., 1., 0.33],
                (3, _, true) => [0.32, 28., 1., 0.],
                (3, _, false) => [0., 1., 0., 0.],
                (_, true, _) => [0.72, 56., if solid { 1. } else { 0. }, 0.],
                _ => finish.map_or(if solid { [0.13, 30., 1., 0.] } else { [0.055, 24., 0., 0.] }, |f| f.response(solid)),
            };
            // Flag 4 keeps the sky and the far scenery out of the fog (PS2 dumps of 160 and 309); the fighters are in it.
            let fog = stage.is_none_or(|s| s.1 & 4 == 0);
            for v in &mut vertices {
                if fog {
                    v.normal[3] = 16.;
                }
                v.material = layer.map_or(response, |(_, cell)| cell);
            }
            if group == 3 && !background && layer.is_none() {
                ground.extend(indices.as_chunks::<3>().0.iter().map(|face| face.map(|i| Vec3::from_array(vertices[i as usize].pos))).filter(level).flatten());
                floor.extend(indices.as_chunks::<3>().0.iter().filter_map(|face| {
                    let tri = face.map(|i| &vertices[i as usize]);
                    Patch::new(tri.map(|v| Vec3::from_array(v.pos)), tri.map(|v| Vec3::from_slice(&v.color)))
                }));
            }
            let picture = match (tex, &pixels) {
                (Some(t), Some(rgba)) => (t.w, t.h, &rgba[..], if solid { Filter::Gloss } else { Filter::Smooth }),
                _ => (1, 1, &[255; 4][..], Filter::Sharp),
            };
            let kind = layer.map_or(if group == 3 { Surface::Scenery } else { Surface::Actor }, |(kind, _)| kind);
            let flow = match stage {
                Some((_, _, Some(Motion::Flow(speed)))) => Some(speed),
                _ => None,
            };
            let mesh = r.mesh(picture, kind, group != 3 || flow.is_some(), &vertices, &indices);
            parts.push(Part { mesh, lit: layer.is_none(), flow, vertices, indices, remap });
        }
        ensure!(!parts.is_empty(), "empty model {group}/{slot}");
        Ok(Self { model, lining, parts, floor, ground })
    }
    /// The moving textures at a tick.
    fn run(&mut self, r: &G, tick: usize) {
        for part in &mut self.parts {
            let Some(flow) = part.flow else { continue };
            // (whole textures passed do not show, and small numbers stay exact)
            let by = (flow * (tick as f32 / 60.)).fract_gl();
            let mut moved = part.vertices.clone();
            for v in &mut moved {
                v.uv = (Vec2::from(v.uv) + by).to_array();
            }
            r.update(&mut part.mesh, &moved);
        }
    }
    fn place(&mut self, r: &G, bones: &[Mat4], exposure: f32) -> Result<()> {
        let mut points = self.model.pose(bones)?;
        self.lining.hold(&mut points);
        for part in &mut self.parts {
            for (vertex, &id) in part.vertices.iter_mut().zip(&part.remap) {
                let (point, normal) = points[id];
                vertex.pos = point.to_array();
                vertex.normal = normal.extend(0.).to_array();
                if part.lit {
                    vertex.material[3] = exposure;
                }
            }
            r.update(&mut part.mesh, &part.vertices);
        }
        Ok(())
    }
    fn meshes<'a>(&'a self, list: &mut Vec<&'a G::Mesh>) {
        list.extend(self.parts.iter().map(|p| &p.mesh))
    }
}
// The short pleated skirts are authored flat in the horizontal plane.
// Rotate the original chains from the hips towards gravity. Let each panel
// flare over the nearer thigh, including a lifted knee during a kick.
struct Skirt(Vec<(usize, Vec<usize>)>);
impl Skirt {
    fn new(model: &Model) -> Self {
        let mut panels = Vec::new();
        for (i, joint) in model.joints.iter().enumerate() {
            if joint.parent != Some(12) || !joint.name.starts_with("SK") || !joint.name.ends_with("__swing") || !joint.name.as_bytes().get(2).is_some_and(u8::is_ascii_digit) {
                continue;
            }
            let mut chain = vec![i];
            for (child, joint) in model.joints.iter().enumerate().skip(i + 1) {
                if joint.parent.is_some_and(|j| chain.contains(&j)) {
                    chain.push(child);
                }
            }
            panels.push((i, chain));
        }
        Self(panels)
    }
    fn pose(&self, bones: &mut [Mat4]) {
        if self.0.is_empty() || bones.len() <= 18 {
            return;
        }
        let hip = bones[12].w_axis.truncate();
        let down = (Vec3::NEG_Y + bones[12].x_axis.truncate() * 0.4).normalize_or_zero();
        for (root, chain) in &self.0 {
            let pivot = bones[*root].w_axis.truncate();
            let relative = pivot - hip;
            let radial = (relative - down * relative.dot(down)).normalize_or_zero();
            let axis = bones[*root].x_axis.truncate().normalize_or_zero();
            if axis.dot(radial) < 0.45 {
                continue;
            }
            let mut open = 0.32f32;
            for thigh in [13, 17] {
                let knee = bones[thigh + 1].w_axis.truncate();
                let leg = knee - bones[thigh].w_axis.truncate();
                let near = (knee - hip).normalize_or_zero().dot(radial).max(0.);
                let angle = leg.dot(radial).atan2(leg.dot(down).max(0.));
                open = open.max(0.32 + near * angle.clamp(0., 1.35));
            }
            let (sin, cos) = open.sin_cos();
            let q = Quat::from_rotation_arc(axis, (radial * sin + down * cos).normalize_or_zero());
            let transform = Mat4::from_rotation_translation(q, pivot - q * pivot);
            for &index in chain {
                bones[index] = transform * bones[index];
            }
        }
    }
}

enum Source<'a> {
    Local(&'a Fight, Option<Cut>),
    Guest(u32, Option<&'a [Mat4]>),
}
pub struct Player<G: Gpu> {
    guest_voices: Option<super::voices::Bank>,
    speech: f32,
    correctives: super::correctives::Correctives,
    hair: Hair,
    cloth: super::cloth::Cloth,
    skirt: Skirt,
    feet: Feet,
    hands: Option<Hands>,
    body: Object<G>,
    weapon: Option<Object<G>>,
    weapon_style: Option<usize>,
    trail: super::trail::Trail,
    root: std::path::PathBuf,
}
impl<G: Gpu> Player<G> {
    /// The dust of its fall, its Soul Charge and its weapon's trail, seen from `eye`.
    pub fn flourish(&self, sparks: &mut super::effects::Sparks, actor: &Actor, eye: Vec3) -> Result<()> {
        if actor.action == Action::Down && actor.fall_distance == 0. && actor.frame < 16 {
            sparks.dust(actor.position + Vec3::Y * actor.elevation, actor.frame, eye);
        }
        sparks.aura(actor, &self.body.model, eye)?;
        if let Action::Strike(id) = actor.action
            && actor.style.strikes[id].mask & 0x00f0_0000 != 0
        {
            sparks.trail(actor, 0);
        }
        Ok(())
    }
    pub fn load(r: &G, root: &Path, actor: &Actor, outfit: usize) -> Result<Self> {
        let slot = fighter_slot(actor.slot) + outfit;
        let bytes = record(root, 4, slot)?;
        let parts = sections(&bytes);
        let body = Object::read(r, &parts, 4, slot, false, false)?;
        Ok(Self {
            guest_voices: None,
            speech: 0.,
            hands: Hands::load(root).map_err(|e| kumite_sdk::log(&format!("hands: {e:#}"))).ok(),
            correctives: super::correctives::Correctives::new(&body.model.joints, parts[0]),
            hair: Hair::new(&body.model),
            cloth: super::cloth::Cloth::new(&body.model.joints, parts[0]),
            skirt: Skirt::new(&body.model),
            feet: Feet::new(&body.model),
            body,
            weapon: None,
            weapon_style: None,
            trail: Default::default(),
            root: root.to_owned(),
        })
    }
    pub fn load_guest(r: &G, root: &Path, actor: &Actor, outfit: usize) -> Result<Self> {
        let mut player = Self::load(r, root, actor, outfit)?;
        player.guest_voices = Some(super::voices::Bank::read(root, actor.slot));
        Ok(player)
    }
    pub fn guest_voice(&self, guest: &crate::rules::guest::Guest, phase: ok_pak_common::versus::Phase) -> Option<std::sync::Arc<[f32]>> {
        self.guest_voices.as_ref()?.guest(guest, phase)
    }
    /// How far the mouth is open from now on, 0 to 1.
    pub fn speak(&mut self, open: f32) {
        self.speech = open;
    }
    pub fn prepare_guest(&mut self, r: &G, guest: &crate::rules::guest::Guest, paired: Option<&[Mat4]>) -> Result<()> {
        self.pose(r, &guest.actor, &[], Source::Guest(guest.tick, paired))?;
        Ok(())
    }
    /// The corners of the body and its weapon as they were last posed, and the triangles between them.
    pub fn shape(&self) -> (Vec<Vec3>, Vec<u32>) {
        let (mut points, mut triangles) = (Vec::new(), Vec::new());
        for part in self.body.parts.iter().chain(self.weapon.iter().flat_map(|w| &w.parts)) {
            let first = points.len() as u32;
            points.extend(part.vertices.iter().map(|v| Vec3::from_array(v.pos)));
            triangles.extend(part.indices.iter().map(|i| first + i));
        }
        (points, triangles)
    }
    pub fn meshes<'a>(&'a self, out: &mut Vec<&'a G::Mesh>) {
        self.body.meshes(out);
        if let Some(w) = &self.weapon {
            w.meshes(out);
        }
    }
    fn pose(&mut self, r: &G, actor: &Actor, floor: &[Patch], src: Source<'_>) -> Result<Framing> {
        let (local, cut, clock, paired) = match src {
            Source::Local(f, c) => (Some(f), c, (f.round, f.time + f.finished), None),
            Source::Guest(t, p) => (None, None, (0, t as usize), p),
        };
        let style = actor.style.owner;
        let weapon_slot = fighter_slot(style) + 16 + actor.style.weapon;
        if self.weapon_style != Some(weapon_slot) {
            self.weapon = if style == 23 { None } else { Some(Object::actor(r, &self.root, weapon_slot, true)?) };
            self.weapon_style = Some(weapon_slot);
        }
        let mut world = actor.world();
        let mut ground = actor.position + Vec3::Y * actor.elevation;
        let (frame, stamp) = if let (Some(fight), Some(take)) = (local, cut)
            && let Some((seat, clip)) = take.clip(fight)
        {
            let frame = clip.sample(take.tick);
            let offset = frame.pose.root - clip.sample(0).pose.root;
            let shift = world.transform_vector3(Vec3::new(offset.x, 0., offset.z));
            let moved = fight.presentation_ground(actor, shift);
            world.w_axis += (moved - ground).extend(0.);
            ground = moved;
            (frame, (240 + seat as u8, take.tick))
        } else {
            (actor.pose(), clock)
        };
        let mut matrices = frame.matrices(&self.body.model, world)?;
        if let Some(adjusted) = paired.filter(|p| p.len() >= 21) {
            let original = matrices.clone();
            matrices[..21].copy_from_slice(&adjusted[..21]);
            for i in 21..matrices.len() {
                if let Some(j) = self.body.model.joints[i].parent {
                    matrices[i] = matrices[j] * original[j].inverse() * original[i];
                }
            }
        }
        let forward = world.z_axis.truncate();
        let resting = cut.is_none() && matches!(actor.action, Action::Idle | Action::Guard | Action::Crouch);
        let lift = if paired.is_some() || actor.airborne() || actor.downed() || actor.fall_distance > 0. {
            0.
        } else {
            self.feet.plant(&self.body.model, &mut matrices, ground.y, forward, resting, |p| {
                let y = local.map_or(Some(ground.y), |f| f.floor_height(p))?;
                Some(light::surface(floor, Vec3::new(p.x, y, p.z)).map_or(y, |(height, _)| height))
            })
        };
        world.w_axis.y += lift;
        let performance = cut.zip(local).and_then(|(c, f)| c.clip(f)).map(|(_, anim)| anim);
        if let Some(clip) = performance {
            clip.place_wrists(stamp.1, &self.body.model.joints, &mut matrices);
        }
        if let Some(hands) = &self.hands {
            hands.pose(&self.body.model.joints, &mut matrices, style, &frame, stamp.1, performance);
        }
        let pain = if cut.is_none() && actor.action == Action::Hurt { 1. - (actor.frame as f32 / 15.).min(1.) } else { 0. };
        let tick = cut.map_or(clock.1, |c| c.tick);
        super::expression::apply(&self.body.model.joints, &mut matrices, tick + actor.slot * 47, if cut.is_some() || local.is_none() { self.speech } else { 0. }, pain);
        self.correctives.pose(&mut matrices);
        self.skirt.pose(&mut matrices);
        ground.y = light::surface(floor, ground).map_or(ground.y, |(y, _)| y);
        self.hair.pose(&mut matrices, stamp, ground.y);
        self.cloth.pose(&mut matrices, stamp, ground.y);
        let exposure = light::exposure(floor, ground);
        self.body.place(r, &matrices, exposure)?;
        if let Some(weapon) = &mut self.weapon {
            let mut transforms = frame.weapon_matrices(&actor.style, &weapon.model, world, &matrices)?;
            if transforms.is_empty() {
                transforms.push(world)
            }
            self.trail.pose(&weapon.model.joints, &mut transforms, frame.whips(), stamp, ground.y);
            weapon.place(r, &transforms, exposure)?;
        }
        Ok(Framing::new(&matrices, ground))
    }
}
pub struct Preview<G: Gpu> {
    pub id: usize,
    stage: Object<G>,
    light: Lighting,
    polished: bool,
}
impl<G: Gpu> Preview<G> {
    pub fn load(root: &Path, r: &G, id: usize, polished: bool) -> Result<Self> {
        let bytes = record(root, 3, id)?;
        let parts = sections(&bytes);
        let light = Lighting::read(id, parts.get(2).copied().unwrap_or_default());
        let mut stage = Object::read(r, &parts, 3, id, false, false)?;
        // 316 shares its surroundings with 302. 398 shares corridors with 370.
        // Keep the variants' own platforms and lights.
        let surroundings = match id {
            316 => Some(302),
            398 => Some(370),
            _ => None,
        };
        if let Some(source) = surroundings {
            let bytes = record(root, 3, source)?;
            let background = Object::read(r, &sections(&bytes), 3, source, true, false)?;
            stage.parts.extend(background.parts);
        }
        Ok(Self { id, stage, light, polished })
    }
    pub fn meshes(&self) -> Vec<&G::Mesh> {
        let mut out = Vec::new();
        self.stage.meshes(&mut out);
        out
    }
    /// The faces a shadow can lie on, three corners each.
    pub fn ground(&self) -> &[Vec3] {
        &self.stage.ground
    }
    /// Towards the light that casts the shadows, and how much they darken.
    pub fn shadow(&self) -> (Vec3, f32) {
        let slope = self.light.slope();
        (Vec3::new(slope.x, 1., slope.y), 0.54)
    }
    pub fn lighting(&self, camera: &mut Camera, tick: usize) {
        camera.tick = tick as u32;
        self.light.shine(camera);
        if self.polished {
            let pulse = super::scenery::flame_light(self.id, tick);
            camera.fill = (Vec3::new(1., 0.6, 0.2) * pulse).max(Vec3::ZERO).to_array();
        }
        camera.mirror = (self.polished && self.id == 20).then_some(SHRINE_REFLECTION_PLANE);
        camera.background = Some([0; 3]);
        camera.fog = self.light.haze.map(|(colour, line)| (colour.to_array(), line));
    }
}
/// The room before the nearest fighter, for a weapon and for the replay's turn.
const ROOM: f32 = 2.25;
pub(super) struct Scene {
    arena: Preview<Sdk>,
    players: Vec<Player<Sdk>>,
    pub effects: Effects,
    lens: Option<Lens>,
    shot: Option<Shot>,
    disappeared: Vec<bool>,
    /// In a fight of four: over each head, in the picture's width and height.
    pub heads: [Option<Vec2>; SEATS],
    weapon_only: bool,
    /// How far the camera has turned aside for a wall.
    aside: f32,
}
impl Scene {
    /// The camera's side of the fighters, turned until no wall hides them,
    /// and how much of its near end has to go for one that still does.
    fn clear_view(&mut self, fight: &Fight, target: Vec3, side: Vec3, distance: f32, fighters: &[Vec3]) -> (Vec3, f32) {
        let goal = fight.swing(target, side, distance, fighters);
        self.aside += (goal - self.aside) * 0.07;
        let side = Quat::from_rotation_y(self.aside) * side;
        (side, fight.hidden(target, side, distance, fighters, ROOM).min(ROOM - 0.35))
    }
    pub fn load(root: &Path, r: &Sdk, stage: Preview<Sdk>, actors: &[Actor], outfits: &[usize]) -> Result<Self> {
        Ok(Self {
            arena: stage,
            disappeared: Vec::new(),
            heads: [None; SEATS],
            weapon_only: false,
            aside: 0.,
            shot: None,
            lens: None,
            effects: Effects::load(root)?,
            players: actors.iter().zip(outfits).map(|(actor, &outfit)| Player::load(r, root, actor, outfit)).collect::<Result<_>>()?,
        })
    }
    fn performance(&mut self, r: &Sdk, fight: &Fight, cut: Cut) -> Result<Camera> {
        self.effects.begin();
        let t = cut.tick as f32 / cut.duration(fight) as f32;
        let eased = t * t * (3. - 2. * t);
        let mut camera = if matches!(cut.shot, Shot::Result | Shot::Parting(_)) {
            let actor = &fight.actors[0];
            let body = self.players[0].pose(r, actor, &self.arena.stage.floor, Source::Local(fight, Some(cut)))?;
            // (Voldo ends head down: the higher of head and hips counts)
            let head = body.head.with_y(body.head.y.max(body.points[12].y)) + Vec3::Y * (fight.actors[1].style.size() - actor.style.size() - 0.05);
            let lens = Lens::follow(self.lens, FIGHTER_IDS[actor.slot], cut.tick, head, actor.yaw);
            self.lens = Some(lens);
            let mut cam = lens.camera();
            let slope = self.arena.light.slope();
            cam.shadow = Some(Shadow { toward: [slope.x, 1., slope.y], floor: body.ground.y, alpha: 0.54, around: [body.ground, body.head].map(|p| p.to_array()) });
            cam
        } else if let Some((i, _)) = cut.clip(fight) {
            let actor = &fight.actors[i];
            let body = self.players[i].pose(r, actor, &self.arena.stage.floor, Source::Local(fight, Some(cut)))?;
            let ground = body.ground;
            let (turn, pitch) = cut.angles(fight, eased);
            let (eye, target, distance) = body.camera(turn, pitch, eased, r.aspect, matches!(cut.shot, Shot::Entrance(_)));
            let eye = fight.before_wall(target, eye);
            let mut cam = Camera::new(eye.to_array(), target.to_array(), 0.63);
            cam.clip = [(distance.min(eye.distance(target)) - 2.15).max(0.1), 10000.];
            let slope = self.arena.light.slope();
            cam.shadow = Some(Shadow { toward: [slope.x, 1., slope.y], floor: ground.y, alpha: 0.54, around: [ground, body.head].map(|p| p.to_array()) });
            cam
        } else if let Shot::Continue(i) | Shot::Over(i) = cut.shot {
            // Around the beaten fighter, nearer and higher.
            let tick = cut.tick as f32 + if matches!(cut.shot, Shot::Over(_)) { 10. * NUMBER as f32 } else { 0. };
            let near = (tick / 600.).min(1.);
            let actor = &fight.actors[i];
            let goal = self.players[i].pose(r, actor, &self.arena.stage.floor, Source::Local(fight, None))?.ground + Vec3::Y * 0.3;
            let (yaw, radius) = (actor.yaw + tick * 0.0075, 4.2 - 1.7 * near);
            let eye = fight.before_wall(goal, goal + Vec3::new(yaw.sin() * radius, 1.1 + 1.3 * near, yaw.cos() * radius));
            let mut cam = Camera::new(eye.to_array(), goal.to_array(), 0.63);
            cam.clip = [0.3, 10000.];
            cam
        } else {
            let yaw = -0.98 + eased * 1.15;
            let radius = 6.6 - eased * 2.2;
            let floor = fight.floor_height(Vec3::ZERO).unwrap_or(0.);
            let goal = Vec3::Y * (floor + 0.77);
            let eye = goal + Vec3::new(yaw.sin() * radius, 2.7 - eased * 1.87, yaw.cos() * radius);
            let mut cam = Camera::new(eye.to_array(), goal.to_array(), 0.87);
            cam.clip = [(radius - 4.0).max(0.1), 10000.];
            cam
        };
        self.arena.lighting(&mut camera, cut.tick);
        self.arena.stage.run(r, cut.tick);
        Ok(camera)
    }
    pub fn prepare(&mut self, r: &Sdk, fight: &Fight, cut: Option<Cut>, replay: Option<f32>, speech: f32) -> Result<Camera> {
        self.shot = cut.map(|c| c.shot);
        self.weapon_only = cut.is_none() && fight.mission.as_ref().is_some_and(|m| m.hide_body());
        self.disappeared = fight.actors.iter().map(|a| cut.is_none() && a.fall_distance > 4.5).collect();
        if let Some(take) = cut {
            if let Some((seat, _)) = take.clip(fight) {
                self.players[seat].speech = speech;
            }
            return self.performance(r, fight, take);
        }
        let [a, b] = fight.actors.each_ref().map(|p| p.position + Vec3::Y * p.elevation);
        let shrine = self.arena.id == 20;
        let mut target = (a + b) * 0.5 + Vec3::Y * if shrine { 1.0 } else { 1.08 };
        let separation = a.distance(b);
        let distance = (3.82 + 0.78 * (separation - 1.6).max(0.)).max((separation + 2.5) / (r.aspect * 0.72));
        // During a throw the two roots can cross or coincide. Keep the
        // original viewing side and frame the airborne and grounded bodies.
        let side = fight.screen_right().cross(Vec3::Y);
        let phase = fight.throw_phase();
        let arc = phase.map_or(0., |t| (t * std::f32::consts::PI).sin().powi(2));
        // Reuse the two rendered poses. Some reaction clips contain their
        // own vertical travel without a simulated launch (e.g. row 346).
        let mut pose = |i: usize| self.players[i].pose(r, &fight.actors[i], &self.arena.stage.floor, Source::Local(fight, None));
        let bodies = [pose(0)?, pose(1)?];
        let (focus, half_height) = Framing::fight_height(&bodies, target.y);
        target.y = focus;
        // Use a longer lens in the shrine. Preserve the vertical extent as
        // the camera backs away, and keep foreground walls out of the shot.
        let (distance, elevation, fov) = if shrine { (distance * 1.52, 0.50, 0.435) } else { (distance, 0.75, 0.66) };
        let distance = distance.max(half_height / (0.5_f32 * fov).tan() + 0.42);
        // From afar while a round is called.
        let far = (fight.opening as f32 / 60. - 1.).max(0.);
        let back = 1. + 1.4 * far * far;
        let (distance, elevation) = (distance * back, elevation * back);
        let angle = replay.map_or(0., |t| (t - 0.5) * 0.76);
        let side = Quat::from_rotation_y(0.48 * arc + angle) * side;
        let (side, wall) = self.clear_view(fight, target, side, distance, &[a, b]);
        let eye = target + side * distance + Vec3::Y * (elevation + arc * 0.85);
        let mut cam = Camera::new(eye.to_array(), target.to_array(), fov);
        // Allow space in front of both fighters, including a long weapon
        // and the near end of the action when the replay camera turns.
        let depth = side.dot(b - a).abs() * 0.5;
        // (but not the floor at the lower edge, unless a wall is there)
        let height = eye.y - a.y.min(b.y);
        let floor = height / ((eye.y - target.y).atan2(distance) + fov * 0.5).sin() * (fov * 0.5).cos();
        let open = [target, a, b].iter().all(|p| fight.sight(*p, eye) == 1.);
        let near = distance - depth - ROOM + wall;
        cam.clip = [if open { near.min(floor * 0.95) } else { near }.max(0.1), 10000.];
        self.arena.lighting(&mut cam, fight.time + fight.finished);
        self.arena.stage.run(r, fight.time + fight.finished);
        let slope = self.arena.light.slope();
        let [ga, gb] = [a, b].map(|p| light::surface(&self.arena.stage.floor, p).map_or(p.y, |(y, _)| y));
        cam.shadow = Some(Shadow { toward: [slope.x, 1., slope.y], floor: ga.min(gb), alpha: 0.54, around: [a, b].map(|p| p.to_array()) });
        self.flourish(r, &mut cam, &fight.actors, &fight.impacts, fight.finished)?;
        Ok(cam)
    }
    /// The dust, sparks, glow and trails of the fighters.
    fn flourish(&mut self, r: &Sdk, cam: &mut Camera, actors: &[Actor], impacts: &[Option<Impact>], finished: usize) -> Result<()> {
        self.effects.begin();
        for (i, (actor, p)) in actors.iter().zip(&self.players).enumerate() {
            if actor.action == Action::Down && actor.fall_distance == 0. && actor.frame < 16 {
                let at = actor.position + Vec3::Y * actor.elevation;
                let ground = light::surface(&self.arena.stage.floor, at).map_or(at.y, |(y, _)| y);
                self.effects.dust(at.with_y(ground), actor.frame, cam);
            }
            if let Some(hit) = &impacts[i] {
                self.effects.contact(i, hit, &p.body.model, cam, r.aspect)?;
            }
            self.effects.aura(actor, &p.body.model, cam)?;
            if finished < 5
                && let Action::Strike(id) = actor.action
                && actor.style.strikes[id].mask & 0x00f0_0000 != 0
            {
                self.effects.trail(actor, finished);
            }
        }
        Ok(())
    }
    /// A fight of four, the camera as far as it takes to see all who are left.
    pub fn prepare_four(&mut self, r: &Sdk, melee: &Melee) -> Result<Camera> {
        (self.shot, self.weapon_only) = (None, false);
        self.disappeared = melee.actors.iter().map(|a| a.fall_distance > 4.5).collect();
        let fight = melee.view();
        let [a, b] = melee.span();
        let shrine = self.arena.id == 20;
        let mut target = (a + b) * 0.5 + Vec3::Y * if shrine { 1.0 } else { 1.08 };
        let separation = a.distance(b);
        let distance = (3.82 + 0.78 * (separation - 1.6).max(0.)).max((separation + 2.5) / (r.aspect * 0.72));
        let side = melee.right.cross(Vec3::Y);
        let mut bodies = Vec::new();
        for (actor, player) in melee.actors.iter().zip(&mut self.players) {
            bodies.push(player.pose(r, actor, &self.arena.stage.floor, Source::Local(&fight, None))?);
        }
        let heads: Vec<Vec3> = bodies.iter().map(|b| b.head).collect();
        let mut i = 0;
        bodies.retain(|_| (melee.alive(i), i += 1).0);
        let (focus, half_height) = if bodies.is_empty() { (target.y, 1.08) } else { Framing::fight_height(&bodies, target.y) };
        target.y = focus;
        let (distance, elevation, fov) = if shrine { (distance * 1.52, 0.70, 0.435) } else { (distance, 1.15, 0.66) };
        let distance = distance.max(half_height / (0.5_f32 * fov).tan() + 0.42);
        let far = (melee.opening as f32 / 60. - 1.).max(0.);
        let back = 1. + 1.4 * far * far;
        let (distance, elevation) = (distance * back, elevation * back);
        let standing: Vec<Vec3> = (0..SEATS).filter(|&i| melee.alive(i)).map(|i| melee.actors[i].position).collect();
        let (side, cut) = self.clear_view(&fight, target, side, distance, &standing);
        let eye = target + side * distance + Vec3::Y * elevation;
        let mut cam = Camera::new(eye.to_array(), target.to_array(), fov);
        // (as for two: room for the nearest and its weapon, but not without the floor at the lower edge)
        let depth = melee.actors.iter().map(|p| side.dot(p.position - target)).fold(0., f32::max);
        let height = eye.y - a.y.min(b.y);
        let floor = height / ((eye.y - target.y).atan2(distance) + fov * 0.5).sin() * (fov * 0.5).cos();
        // (a wall in between is cut no further than past itself: four stand far apart, with much floor before them)
        let wall = (1. - fight.sight(target, eye)) * distance;
        let limit = if wall < 0.01 { floor * 0.95 } else { wall + 0.6 };
        let near = distance - depth - ROOM;
        cam.clip = [near.min(limit).max(if cut > 0. { near + cut } else { 0.1 }).max(0.1), 10000.];
        self.arena.lighting(&mut cam, melee.time + melee.finished);
        self.arena.stage.run(r, melee.time + melee.finished);
        let slope = self.arena.light.slope();
        let ground = [a, b].map(|p| light::surface(&self.arena.stage.floor, p).map_or(p.y, |(y, _)| y));
        cam.shadow = Some(Shadow { toward: [slope.x, 1., slope.y], floor: ground[0].min(ground[1]), alpha: 0.54, around: [a, b].map(|p| p.to_array()) });
        self.flourish(r, &mut cam, &melee.actors, &melee.impacts, melee.finished)?;
        let view = super::gpu::projection(&cam, r.aspect);
        self.heads = std::array::from_fn(|i| {
            let clip = view * (heads[i] + Vec3::Y * 0.34).extend(1.);
            (melee.alive(i) && clip.w > 0.).then(|| Vec2::new(0.5, -0.5) * clip.truncate().truncate() / clip.w + Vec2::splat(0.5))
        });
        Ok(cam)
    }
    /// Fighter `i` takes the first place: the winner of four, for the scene after the match.
    pub fn first(&mut self, i: usize) {
        self.players.swap(0, i);
    }
    pub fn draw(&self, mut cam: Camera) -> Camera {
        let mut meshes = Vec::new();
        self.arena.stage.meshes(&mut meshes);
        for (i, p) in self.players.iter().enumerate() {
            match self.shot {
                Some(Shot::Arena | Shot::Naming | Shot::Ranking(_)) => break,
                Some(Shot::Entrance(n) | Shot::Victory(n)) if i != n => continue,
                Some(Shot::Result | Shot::Parting(_)) if i != 0 => continue,
                _ => {}
            }
            if self.disappeared.get(i) == Some(&true) {
                continue;
            }
            if !self.weapon_only || i == 0 || p.weapon.is_none() {
                p.body.meshes(&mut meshes);
            }
            if let Some(w) = &p.weapon {
                w.meshes(&mut meshes);
            }
        }
        cam.meshes = meshes.iter().map(|m| m.id()).collect();
        cam.sparks = self.effects.sparks();
        cam
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadows_lie_on_level_faces_near_the_ring() {
        let floor = [Vec3::ZERO, Vec3::X, Vec3::Z];
        assert!(level(&floor));
        assert!(!level(&[Vec3::ZERO, Vec3::X, Vec3::Y]));
        assert!(!level(&floor.map(|p| p + Vec3::X * 100.)));
    }

    #[test]
    fn skin_keeps_coverage_and_uses_a_softer_highlight() {
        let light = model::Lighting { ambient: Vec3::new(0.10, 0.07, 0.06), diffuse: Vec3::ONE, specular: Vec3::new(0.25, 0.19, 0.12), focus: 5.09 };
        let skin = Finish::read(light);
        let steel = Finish::read(model::Lighting { ambient: Vec3::ZERO, specular: Vec3::splat(0.8), focus: 9.47, ..light });
        assert_eq!(skin.response(true)[2], 2.);
        assert_eq!(skin.response(false)[2], 0.);
        assert_eq!(steel.response(true)[2], 1.);
        assert!(skin.strength < steel.strength && skin.focus < steel.focus);
    }

    #[test]
    fn short_skirt_stays_attached_and_moves_with_the_knee() {
        let joint = model::Joint { name: String::new(), parent: None, translation: Vec3::ZERO, rotation: Vec3::ZERO };
        let mut model = Model { joints: vec![joint; 24], ..Default::default() };
        model.joints[21].parent = Some(12);
        model.joints[21].name = "SK1L1__swing".into();
        model.joints[22].parent = Some(21);
        model.joints[23].parent = Some(12);
        model.joints[23].name = "belt1__swing".into();
        let skirt = Skirt::new(&model);
        let mut pose = [Mat4::IDENTITY; 24];
        pose[12] = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        pose[14] = Mat4::from_translation(-Vec3::Y * 0.4);
        pose[18] = pose[14];
        pose[21] = Mat4::from_translation(Vec3::X * 0.11);
        pose[22] = Mat4::from_translation(Vec3::X * 0.41);
        let mut raised = pose;
        raised[14] = Mat4::from_translation(Vec3::X * 0.4);
        skirt.pose(&mut pose);
        skirt.pose(&mut raised);
        assert!(pose[22].w_axis.y < -0.25 && raised[22].w_axis.y > -0.05);
        for bones in [pose, raised] {
            assert!((bones[21].w_axis.x - 0.11).abs() < 1e-5);
            assert!((bones[22].w_axis.distance(bones[21].w_axis) - 0.30).abs() < 1e-5);
            assert_eq!(bones[23], Mat4::IDENTITY);
        }
    }

    // A vertex shared by two bones must reconstruct the same point from
    // either weighted local position in the neutral pose. The standard US
    // face palette spans the brows through the tongue. Exclude rigid masks.
    #[test]
    #[ignore = "needs an exported US disc in OK_SC2"]
    fn face_influences_agree_in_every_costume() -> Result<()> {
        use ok_soulcalibur2_converter::FIGHTER_IDS;
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").expect("set OK_SC2"));
        let mut checked = 0;
        for i in 0..FIGHTER_IDS.len() {
            for n in 0..8 {
                let slot = fighter_slot(i) + n;
                if !root.join(format!("olk/4-{slot}.bin")).is_file() {
                    continue;
                }
                let bytes = record(&root, 4, slot)?;
                let data = sections(&bytes)[0];
                let model = model::read(data, &texture::textures(data)?)?;
                if model.joints.get(79).is_none_or(|j| j.name != "AGO") {
                    continue;
                }
                let world = model::world(&model.joints)?;
                let mut count = 0;
                let mut sum = 0.;
                for vertex in &model.vertices {
                    let weights = &model.weights[vertex.weights.clone()];
                    if !weights.iter().any(|w| (60..=85).contains(&w.joint)) {
                        continue;
                    }
                    let point = |w: &model::Influence| (world[w.joint as usize] * w.position).truncate() / w.position.w;
                    for pair in weights.windows(2) {
                        if pair[0].position.w.min(pair[1].position.w) < 0.01 {
                            continue;
                        }
                        sum += point(&pair[0]).distance(point(&pair[1]));
                        count += 1;
                    }
                }
                if count > 0 {
                    assert!(sum / (count as f32) < 0.00001, "face bind mismatch in slot {slot}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 50);
        Ok(())
    }
}
