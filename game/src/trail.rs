//! What swings after a weapon: the outer pieces of a whip, a banner, a tassel. Only for the picture.
use glam::{Mat4, Quat, Vec3};
use ok_soulcalibur2_converter::model::Joint;

/// The most a piece bends from the one before it: a whip's, and a banner's, which its pole holds.
const BEND: [f32; 2] = [0.6, 0.12];
const GRAVITY: f32 = 9.8 / 3600.;

#[derive(Default)]
pub(super) struct Trail {
    /// Each joint's far end, now and a tick before.
    tips: Vec<[Vec3; 2]>,
    stamp: Option<(u8, usize)>,
}
impl Trail {
    pub(super) fn pose(&mut self, joints: &[Joint], bones: &mut [Mat4], whips: bool, stamp: (u8, usize), floor: f32) {
        let loose = |i: usize, name: &str| if name.starts_with("BUKI_") { whips && i > 2 } else { name.starts_with("hata") || name.starts_with("bonbon") };
        let ticks = self.stamp.filter(|s| s.0 == stamp.0 && self.tips.len() == bones.len()).and_then(|s| stamp.1.checked_sub(s.1)).filter(|n| *n <= 4);
        self.stamp = Some(stamp);
        self.tips.resize(bones.len(), [Vec3::ZERO; 2]);
        let still = bones.to_vec();
        for (i, joint) in joints.iter().enumerate().take(bones.len()) {
            let Some(parent) = joint.parent else { continue };
            let base = bones[parent] * still[parent].inverse() * still[i];
            let (pivot, along) = (base.w_axis.truncate(), base.x_axis.truncate().normalize_or(Vec3::X));
            let length = joints.iter().position(|j| j.parent == Some(i)).map_or(0.1, |next| still[next].w_axis.distance(still[i].w_axis)).max(0.03);
            let rest = pivot + along * length;
            let [tip, before] = &mut self.tips[i];
            if !loose(i, &joint.name) {
                (bones[i], *tip, *before) = (base, rest, rest);
                continue;
            }
            // (over a metre in a few ticks: another place, not a swing)
            match ticks.filter(|_| tip.distance_squared(rest) < 1.) {
                None => (*tip, *before) = (rest, rest),
                Some(ticks) => {
                    for _ in 0..ticks {
                        let next = *tip + (*tip - *before) * 0.92 - Vec3::Y * GRAVITY;
                        *before = *tip;
                        *tip = next.with_y(next.y.max(floor + 0.02));
                    }
                }
            }
            let toward = (*tip - pivot).normalize_or(along);
            let most = BEND[usize::from(joint.name.starts_with("hata"))];
            let bent = Quat::IDENTITY.slerp(Quat::from_rotation_arc(along, toward), most / along.angle_between(toward).max(most));
            *tip = pivot + bent * along * length;
            bones[i] = Mat4::from_translation(pivot) * Mat4::from_quat(bent) * Mat4::from_translation(-pivot) * base;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whip_hangs_when_let_go_and_keeps_its_length() {
        let joints: Vec<_> = (0..9).map(|i| Joint { name: format!("BUKI_{}", i + 1), translation: Vec3::ZERO, rotation: Vec3::ZERO, parent: (i as usize).checked_sub(1) }).collect();
        let straight: Vec<_> = (0..9).map(|i| Mat4::from_translation(Vec3::new(0.2 * i as f32, 2., 0.))).collect();
        let mut trail = Trail::default();
        for whips in [false, true] {
            let mut bones = straight.clone();
            for tick in 0..240 {
                bones = straight.clone();
                trail.pose(&joints, &mut bones, whips, (0, tick), 0.);
            }
            assert_eq!(bones[8].w_axis.y < 1.5, whips);
            for pair in bones.windows(2) {
                assert!((pair[0].w_axis.distance(pair[1].w_axis) - 0.2).abs() < 0.001);
            }
            assert!(bones[..4].iter().zip(&straight).all(|(a, b)| a.w_axis.abs_diff_eq(b.w_axis, 1e-5)));
        }
    }
}
