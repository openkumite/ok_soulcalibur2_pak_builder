//! Long fights of everybody, watched for what no fight may show.
use super::{data, Action, Fight, Pad, Vec3, HOLD, STAGES};
use anyhow::Result;
use std::{collections::BTreeMap, path::PathBuf};

/// What was seen wrong: how often, how bad at the worst, and where first.
#[derive(Default)]
struct Notes(BTreeMap<String, (usize, f32, String)>);
impl Notes {
    fn add(&mut self, what: String, size: f32, at: impl Fn() -> String) {
        let n = self.0.entry(what).or_insert_with(|| (0, 0., String::new()));
        n.0 += 1;
        if size > n.1 {
            (n.1, n.2) = (size, at());
        }
    }
}

struct Last {
    hips: Vec3,
    yaw: f32,
    action: Action,
    row: [Option<usize>; 2],
}

fn kind(a: Action) -> String {
    let s = format!("{a:?}");
    s.split('(').next().unwrap_or_default().into()
}

/// A match of `picks`, `ticks` long; `pads` gives the input.
fn watch(root: &std::path::Path, picks: [usize; 2], stage: usize, ticks: usize, notes: &mut Notes, names: &[String], mut pads: impl FnMut(&mut Fight, usize) -> [Pad; 2]) -> Result<[i32; 2]> {
    let mut f = Fight::on_stage(root, picks, stage)?;
    f.cpu_profile(8);
    f.target_wins = 200;
    let mut last: [Option<Last>; 2] = [None, None];
    let mut held = [(Action::Idle, 0usize); 2];
    let mut quiet = 0;
    for t in 0..ticks {
        let input = pads(&mut f, t);
        let round = f.round;
        f.step(input);
        if f.round != round || f.result.is_some() {
            last = [None, None];
            quiet = 0;
            if f.finished > HOLD + 2 {
                notes.add("round never ends".into(), 1., || format!("{picks:?}"));
            }
            if f.round != round {
                continue;
            }
        }
        quiet = if f.impacts.iter().flatten().any(|h| h.age == 0) || f.pair.is_some() { 0 } else { quiet + 1 };
        if quiet > 900 {
            notes.add("nobody hits for 15 s".into(), quiet as f32, || {
                format!("{} {} stage {stage} t{t}: {:?} {:?} gap {}", names[picks[0]], names[picks[1]], f.actors[0].action, f.actors[1].action, f.actors[0].position.distance(f.actors[1].position))
            });
        }
        for (i, p) in f.actors.iter().enumerate() {
            let at = || format!("{} ({}) against {} stage {stage} t{t} {:?} frame {} rows {:?}", names[picks[i]], p.style.owner, names[picks[1 - i]], p.action, p.frame, p.motion_rows());
            let frame = p.pose();
            let world = p.world();
            let Ok(body) = frame.joint_matrices(&p.style.rig, world) else {
                notes.add("no pose".into(), 1., at);
                continue;
            };
            if !body.iter().all(|m| m.is_finite()) {
                notes.add("not finite".into(), 1., at);
                continue;
            }
            let hips = body[0].w_axis.truncate();
            let floor = p.elevation;
            let low = body.iter().map(|m| m.w_axis.y).fold(f32::MAX, f32::min) - floor;
            if p.fall_distance == 0. && f.pair.is_none() {
                if low < -0.12 {
                    notes.add(format!("under the floor: {} {:?}", kind(p.action), p.motion_rows()[1]), -low, || format!("{} root {} height {}", at(), frame.pose.root, p.response.height));
                }
                if low > 0.45 && !p.airborne() && !matches!(p.action, Action::Jump(_)) {
                    notes.add(format!("over the floor: {} {:?}", kind(p.action), if let Action::Strike(_) = p.action { None } else { p.motion_rows()[1] }), low, || {
                        format!("{} root {} height {}", at(), frame.pose.root, p.response.height)
                    });
                }
            }
            held[i].1 = if held[i].0 == p.action { held[i].1 + 1 } else { 0 };
            held[i].0 = p.action;
            if held[i].1 > 420 && !matches!(p.action, Action::Idle | Action::Guard | Action::Crouch | Action::Advance | Action::Retreat | Action::Step(_)) && f.result.is_none() {
                notes.add(format!("held in {}", kind(p.action)), held[i].1 as f32, at);
            }
            let row = p.motion_rows();
            if let Some(l) = &last[i] {
                let jump = (hips - l.hips).length();
                if jump > 0.3 {
                    notes.add(format!("leaps {} {:?} > {} {:?}", kind(l.action), l.row[1], kind(p.action), row[1]), jump, || format!("{} from rows {:?}", at(), l.row));
                }
                let turn = (frame.pose.yaw + p.yaw - l.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                if turn.abs() > 1.2 && p.action != Action::GetUp && l.action == p.action && f.pair.is_none() {
                    notes.add(format!("spins in {}", kind(p.action)), turn.abs(), at);
                }
            }
            last[i] = Some(Last { hips, yaw: frame.pose.yaw + p.yaw, action: p.action, row });
        }
        {
            let at = f.actors.each_ref().map(|p| p.position);
            let target = (at[0] + at[1]) * 0.5;
            let apart = at[0].distance(at[1]);
            let (side, distance) = (f.screen_right().cross(Vec3::Y), 3.82 + 0.78 * (apart - 1.6).max(0.));
            let now = f.arena.hidden(target, side, distance, &at, 0.95);
            if now > 0. {
                let turn = f.arena.swing(target, side, distance, &at);
                let left = f.arena.hidden(target, glam::Quat::from_rotation_y(turn) * side, distance, &at, 0.95);
                notes.add("a wall hides a fighter".into(), now, || format!("stage {stage} t{t} turn {turn}"));
                if left > 0. {
                    notes.add("no free view".into(), left, || format!("stage {stage} t{t} turn {turn} {at:?}"));
                }
            }
        }
        let [a, b] = &f.actors;
        let gap = (a.position - b.position).length();
        if f.pair.is_none() && gap < 0.3 && [a, b].iter().all(|p| !p.airborne() && !p.downed()) && f.result.is_none() {
            notes.add("one in the other".into(), 0.3 - gap, || format!("{} {} stage {stage} t{t} {:?} {:?}", names[picks[0]], names[picks[1]], a.action, b.action));
        }
    }
    Ok([0, 1].map(|i| i32::from(f.wins[i])))
}

/// 72 matches of a minute each, and what none of them may show.
fn soak(way: impl Fn(usize) -> Box<dyn FnMut(&mut Fight, usize) -> [Pad; 2]> + Sync, pair: impl Fn(usize) -> [usize; 2] + Sync, stage: impl Fn(usize) -> usize + Sync) -> Result<Notes> {
    let root = PathBuf::from(std::env::var_os("OK_SC2").unwrap());
    let names = data::roster(&root)?;
    let all = std::sync::Mutex::new(Notes::default());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= 72 {
                    break;
                }
                let mut notes = Notes::default();
                let wins = watch(&root, pair(n), STAGES[stage(n) % STAGES.len()], 3600, &mut notes, &names, way(n)).unwrap();
                if wins == [0, 0] {
                    notes.add("no round won in a minute".into(), 1., || format!("{:?}", pair(n)));
                }
                let mut all = all.lock().unwrap();
                for (k, (c, size, at)) in notes.0 {
                    let e = all.0.entry(k).or_insert((0, 0., String::new()));
                    e.0 += c;
                    if size > e.1 {
                        (e.1, e.2) = (size, at);
                    }
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    for (what, (n, size, at)) in &all.0 {
        eprintln!("{what}: {n} times, at worst {size:.2}: {at}");
    }
    for (what, (_, size, at)) in &all.0 {
        let limit = match what.as_str() {
            "no pose" | "not finite" | "round never ends" => 0.,
            w if w.starts_with("held in") => 0.,
            w if w.starts_with("under the floor") => 0.35,
            w if w.starts_with("leaps") && w.contains("> Thrown") && !w.starts_with("leaps Thrown") => 0.45,
            w if w.starts_with("leaps") => 1.,
            _ => f32::MAX,
        };
        assert!(*size <= limit, "{what}: {size:.2}: {at}");
    }
    Ok(all)
}

#[test]
#[ignore = "requires a US disc export in OK_SC2"]
fn soak_computer() -> Result<()> {
    let notes = soak(|_| Box::new(|f, _| [f.cpu(0), f.cpu(1)]), |n| [n % 24, (n * 7 + n / 24 * 5 + 1) % 24], |n| n)?;
    assert!(!notes.0.contains_key("no round won in a minute"));
    Ok(())
}

#[test]
#[ignore = "requires a US disc export in OK_SC2"]
fn soak_random_pads() -> Result<()> {
    let pads = |n: usize| -> Box<dyn FnMut(&mut Fight, usize) -> [Pad; 2]> {
        let mut seed = n as u64 * 0x9e37_79b9_7f4a_7c15 + 1;
        let mut hold = [(Pad::default(), 0u64); 2];
        Box::new(move |_, _| {
            for h in &mut hold {
                if h.1 == 0 {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    let dir = seed >> 8 & 15;
                    let buttons = if seed >> 16 & 1 == 0 { 0 } else { (seed >> 20 & 15) as u8 };
                    *h = (Pad { left: dir & 3 == 1, right: dir & 3 >= 2, up: dir >> 2 == 1, down: dir >> 2 == 2, buttons, ..Default::default() }, 1 + (seed >> 32) % 16);
                }
                h.1 -= 1;
            }
            hold.map(|h| h.0)
        })
    };
    soak(pads, |n| [n % 24, (n * 11 + n / 24 * 5 + 3) % 24], |n| n * 5)?;
    Ok(())
}

#[test]
#[ignore = "requires a US disc export in OK_SC2"]
fn the_computer_plays_by_its_chance() -> Result<()> {
    let root = PathBuf::from(std::env::var_os("OK_SC2").unwrap());
    let play = |chance: u32| -> Result<Vec<Vec3>> {
        let mut f = Fight::on_stage(&root, [0, 2], 20)?;
        f.chance(chance);
        Ok((0..600)
            .map(|_| {
                let pads = [f.cpu(0), f.cpu(1)];
                f.step(pads);
                f.actors[0].position
            })
            .collect())
    };
    let first = play(1)?;
    assert_eq!(first, play(1)?);
    assert_ne!(first, play(2)?);
    Ok(())
}
