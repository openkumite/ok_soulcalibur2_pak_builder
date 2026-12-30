//! Garments with a lining: the models give both sides of the fabric the same place, and the renderer draws every face
//! from both sides, so the sides are held a hair apart.
use glam::{IVec3, Vec3};
use ok_soulcalibur2_converter::model::{AlphaUse, Draw, Model};
use std::collections::{BTreeSet, HashMap, HashSet};

/// How far each side lies from the middle of the fabric.
const HALF: f32 = 0.002;

fn place(p: Vec3) -> IVec3 {
    (p * 4000.).round().as_ivec3()
}
fn sorted(mut key: [IVec3; 3]) -> [IVec3; 3] {
    key.sort_unstable_by_key(IVec3::to_array);
    key
}

#[derive(Default)]
pub(super) struct Lining {
    /// The corners on both sides of a fabric.
    sides: Vec<usize>,
    /// A corner of a flap or a trimming: the corners of the face it lies on, its place among them, and how high.
    flaps: Vec<(usize, [usize; 3], [f32; 3], f32)>,
}

/// Cut the two sides of a fabric into the same triangles, and find what has to be held apart.
/// `points` are the corners and normals of the model at rest.
pub(super) fn part(model: &mut Model, points: &[(Vec3, Vec3)]) -> Lining {
    let at = |v: u32| place(points[v as usize].0);
    let normal = |t: [u32; 3]| t.iter().map(|&v| points[v as usize].1).sum::<Vec3>().normalize_or_zero();
    // (a second pass over the same faces, material 9, only adds a shine)
    let mut faces: Vec<(usize, [u32; 3])> = Vec::new();
    for draw in model.draws.iter().filter(|d| d.material != 9) {
        for i in draw.indices.clone().step_by(3) {
            let t = [0, 1, 2].map(|k| model.indices[i + k]);
            let [a, b, c] = t.map(at);
            if a != b && b != c && c != a {
                faces.push((i, t));
            }
        }
    }
    let mut sides: HashMap<[IVec3; 3], Vec<Vec3>> = HashMap::new();
    for &(_, t) in &faces {
        sides.entry(sorted(t.map(at))).or_default().push(normal(t));
    }
    let backed = |sides: &HashMap<[IVec3; 3], Vec<Vec3>>, key: [IVec3; 3], n: Vec3| sides.get(&sorted(key)).is_some_and(|l| l.iter().any(|o| o.dot(n) < -0.3));

    // Where the sides cut a square along different diagonals, a fold brings one through the other.
    let mut edges: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for (f, (_, t)) in faces.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edges.entry([a.min(b), a.max(b)]).or_default().push(f);
        }
    }
    let mut cut = HashSet::new();
    for f in 0..faces.len() {
        for k in 0..3 {
            let t = faces[f].1;
            let [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
            let n = normal(t);
            if cut.contains(&f) || backed(&sides, t.map(at), n) {
                break;
            }
            let Some(&g) = edges[&[a.min(b), a.max(b)]].iter().find(|&&g| g != f && !cut.contains(&g)) else { continue };
            let u = faces[g].1;
            let Some(&d) = u.iter().find(|v| !t.contains(v)) else { continue };
            if normal(u).dot(n) < 0.3 || !backed(&sides, [a, d, c].map(at), n) || !backed(&sides, [d, b, c].map(at), n) {
                continue;
            }
            for (f, new) in [(f, [a, d, c]), (g, [d, b, c])] {
                sides.entry(sorted(new.map(at))).or_default().push(normal(new));
                let (i, face) = &mut faces[f];
                *face = new;
                model.indices[*i..*i + 3].copy_from_slice(&new);
                cut.insert(f);
            }
        }
    }

    let mut doubled: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
    let mut fabric = Vec::new();
    for &(_, t) in &faces {
        let n = normal(t);
        if backed(&sides, t.map(at), n) {
            fabric.push((t.map(|v| v as usize), n));
            for v in t {
                doubled.entry(at(v)).or_default().push(n);
            }
        }
    }
    let mut out = Lining::default();
    if fabric.is_empty() {
        return out;
    }
    let mut over = HashMap::new();
    for (i, &(p, n)) in points.iter().enumerate() {
        // (with the corners of the faces that go on from them)
        if doubled.get(&place(p)).is_some_and(|l| l.iter().any(|o| o.dot(n) > 0.3)) {
            out.sides.push(i);
            continue;
        }
        let faces = fabric.iter().filter(|(_, side)| side.dot(n) > 0.3).filter_map(|(face, side)| Some((*face, above(p, face.map(|v| points[v].0), *side)?)));
        if let Some((face, (at, height))) = faces.min_by(|a, b| a.1 .1.total_cmp(&b.1 .1)) {
            over.insert(i, (face, at, height));
        }
    }
    // What stands higher lies on the fabric only if all of its piece does: a pocket, but not a sleeve.
    let mut pieces: HashMap<IVec3, IVec3> = HashMap::new();
    fn piece(pieces: &mut HashMap<IVec3, IVec3>, mut p: IVec3) -> IVec3 {
        while let Some(&q) = pieces.get(&p).filter(|q| **q != p) {
            // (shorten the way for the next)
            let next = pieces.get(&q).copied().unwrap_or(q);
            pieces.insert(p, next);
            p = q;
        }
        p
    }
    let mut free = HashSet::new();
    for &(_, t) in &faces {
        let own: Vec<_> = t.map(at).into_iter().filter(|p| !doubled.contains_key(p)).collect();
        for p in &own {
            let (a, b) = (piece(&mut pieces, own[0]), piece(&mut pieces, *p));
            pieces.insert(a, b);
        }
    }
    for &(_, t) in &faces {
        for v in t {
            if !over.contains_key(&(v as usize)) && !doubled.contains_key(&at(v)) {
                free.insert(piece(&mut pieces, at(v)));
            }
        }
    }
    out.flaps = over.into_iter().filter(|(i, (.., height))| *height < 0.005 || !free.contains(&piece(&mut pieces, place(points[*i].0)))).map(|(i, (face, at, height))| (i, face, at, height)).collect();
    out
}

/// Where a point lies over a face, and how high, if it lies on it.
fn above(p: Vec3, [a, b, c]: [Vec3; 3], side: Vec3) -> Option<([f32; 3], f32)> {
    let cross = (b - a).cross(c - a);
    let area = cross.length();
    let up = cross / area;
    let at = [(b, c), (c, a), (a, b)].map(|(from, to)| (to - from).cross(p - from).dot(up) / area);
    let height = (p - a).dot(up) * up.dot(side).signum();
    ((-0.0005..0.025).contains(&height) && at.iter().all(|x| *x >= 0.)).then_some((at, height))
}

/// The solid part of a fur can face away from the half-clear hairs over it, and be lit from the wrong side: turn it.
/// `hairy`: whether a texture is half-clear all over.
pub(super) fn turn_fur(model: &mut Model, points: &mut [(Vec3, Vec3)], hairy: impl Fn(usize) -> bool) {
    let corners = |model: &Model, d: &Draw| -> BTreeSet<usize> { model.indices[d.indices.clone()].iter().map(|&v| v as usize).collect() };
    let hairs: Vec<_> = model.draws.iter().filter(|d| d.alpha == Some(AlphaUse::Coverage) && d.texture.is_some_and(&hairy)).map(|d| corners(model, d)).collect();
    if hairs.is_empty() {
        return;
    }
    let solids: Vec<_> = model.draws.iter().filter(|d| d.alpha == Some(AlphaUse::Gloss)).map(|d| corners(model, d)).collect();
    for solid in solids {
        let against = |hair: &BTreeSet<usize>| {
            let count = solid.iter().filter(|&&v| {
                let near = hair.iter().map(|&h| points[h]).min_by(|a, b| a.0.distance_squared(points[v].0).total_cmp(&b.0.distance_squared(points[v].0)));
                near.is_some_and(|(p, n)| p.distance(points[v].0) < 0.03 && n.dot(points[v].1) < -0.5)
            });
            count.count() * 10 > solid.len() * 9
        };
        if hairs.iter().any(against) {
            for v in solid {
                points[v].1 *= -1.;
                for w in &mut model.weights[model.vertices[v].weights.clone()] {
                    w.normal *= -1.;
                }
            }
        }
    }
}

impl Lining {
    pub(super) fn hold(&self, points: &mut [(Vec3, Vec3)]) {
        for &i in &self.sides {
            let (p, n) = &mut points[i];
            *p += *n * HALF;
        }
        // A flap has bones of its own: a bend of the fabric would come through it.
        for &(i, face, at, height) in &self.flaps {
            let [(p, n), (q, m), (r, o)] = face.map(|v| points[v]);
            let up = (n * at[0] + m * at[1] + o * at[2]).normalize_or_zero();
            points[i].0 = p * at[0] + q * at[1] + r * at[2] + up * (height + HALF);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ok_soulcalibur2_converter::model::{Influence, Vertex};

    #[test]
    fn two_sides_of_a_fabric_get_the_same_triangles_and_part() {
        let square = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
        let mut points: Vec<_> = [Vec3::Z, Vec3::NEG_Z].iter().flat_map(|n| square.map(|p| (p, *n))).collect();
        // (and a face of its own elsewhere)
        points.extend([Vec3::X, Vec3::Y, Vec3::Z].map(|p| (p + 5., Vec3::ONE.normalize())));
        // (and a trimming on the front)
        points.push((Vec3::new(0.5, 0.2, 0.002), Vec3::Z));
        let indices = vec![0, 1, 2, 0, 2, 3, 4, 7, 5, 5, 7, 6, 8, 9, 10];
        let draw = Draw { alpha: None, blend: None, motion: None, flags: 0, lighting: None, material: 3, group: 0, texture: None, indices: 0..15 };
        let mut model = Model { indices, draws: vec![draw], ..Default::default() };
        let lining = part(&mut model, &points);
        assert_eq!(lining.sides, (0..8).collect::<Vec<_>>());
        assert_eq!(lining.flaps.iter().map(|f| f.0).collect::<Vec<_>>(), [11]);
        let key = |t: &[u32]| sorted([t[0], t[1], t[2]].map(|v| place(points[v as usize].0)));
        let keys: Vec<_> = model.indices.chunks(3).map(key).collect();
        assert!(keys[..2].iter().all(|k| keys[2..4].contains(k)));
        // (the trimming's own bones leave it behind)
        for (p, _) in &mut points[..8] {
            p.z += 1.;
        }
        lining.hold(&mut points);
        assert!((points[11].0 - Vec3::new(0.5, 0.2, 1.002 + 2. * HALF)).length() < 1e-5);
        assert!((points[0].0.z - points[4].0.z - 2. * HALF).abs() < 1e-6);
    }

    #[test]
    fn a_fur_faces_as_its_hairs_do() {
        let mut points: Vec<_> = [Vec3::NEG_Z, Vec3::Z].iter().flat_map(|n| [Vec3::ZERO, Vec3::X, Vec3::Y].map(|p| (p + *n * 0.005, *n))).collect();
        let draw = |alpha, indices| Draw { alpha: Some(alpha), blend: None, motion: None, flags: 0, lighting: None, material: 3, group: 0, texture: Some(1), indices };
        let weights: Vec<_> = points.iter().map(|&(p, normal)| Influence { world_space: false, joint: 0, position: p.extend(1.), normal }).collect();
        let vertices = (0..6).map(|i| Vertex { weights: i..i + 1, uv: Default::default(), color: Default::default() }).collect();
        let mut model = Model { indices: (0..6).collect(), draws: vec![draw(AlphaUse::Gloss, 0..3), draw(AlphaUse::Coverage, 3..6)], weights, vertices, ..Default::default() };
        turn_fur(&mut model, &mut points, |_| false);
        assert!(points[0].1 == Vec3::NEG_Z);
        turn_fur(&mut model, &mut points, |_| true);
        assert!(points.iter().all(|(_, n)| *n == Vec3::Z) && model.weights.iter().all(|w| w.normal == Vec3::Z));
    }
}
