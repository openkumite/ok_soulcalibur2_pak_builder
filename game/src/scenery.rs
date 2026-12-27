//! What the arenas draw over their solid architecture, and the torches' flicker.
use glam::Vec4;
use kumite_sdk::scene::{Surface, Vertex};
use ok_soulcalibur2_converter::model::{Blend, Motion};

/// The arenas that torches light.
const TORCHES: [usize; 22] = [76, 90, 246, 253, 260, 267, 274, 281, 288, 295, 302, 309, 328, 335, 342, 349, 356, 363, 370, 377, 384, 398];

pub(super) fn flame_light(id: usize, tick: usize) -> f32 {
    // The alternate platform uses the torch packets in the surrounding hall.
    let id = if id == 316 { 302 } else { id };
    if !TORCHES.contains(&id) {
        return 0.;
    }
    let time = tick as f32;
    0.045 + time.mul_add(0.14, id as f32).sin() * 0.025 + (time * 0.37).sin() * 0.018
}

/// What the program multiplies a surface's painted colors by: the burning sky of arena 160 and the rocks before it (a PS2
/// dump).
/// shortcut: the PS2 lets these swell and fade slowly; make them follow the tick when that is measured.
pub(super) fn strength(arena: usize, image: Option<usize>, blend: Option<Blend>) -> Vec4 {
    let (light, alpha) = match (arena, image) {
        // The early arena 0 has 0.5 for a full alpha in all that is blended.
        (0, _) if blend != Some(Blend::Solid) => (1., 2.),
        (160, Some(0)) => (0.42, 1.),
        (160, Some(2)) => (0.52, 0.22),
        (160, Some(3)) => (1., 0.11),
        (160, Some(4)) => (1., 0.12),
        (160, Some(5)) => (1., 0.07),
        _ => (1., 1.),
    };
    Vec4::new(light, light, light, alpha)
}

/// Light, water and haze over the solid scenery, as the packet's blend equation, flags and motion say: how it is drawn, and
/// the sheet's columns, rows, ticks a picture and a factor. None: a solid or cut-out surface.
pub(super) fn layer(blend: Blend, flags: u8, motion: Option<Motion>, rgba: &mut [u8], vertices: &[Vertex]) -> Option<(Surface, [f32; 4])> {
    let cell = match motion {
        Some(Motion::Sheet([columns, rows], rate)) => [columns.into(), rows.into(), 60. / rate.max(1.), 1.],
        _ => [1.; 4],
    };
    let texels = rgba.as_chunks_mut::<4>().0;
    match blend {
        Blend::Add => return Some((Surface::Additive, cell)),
        // What takes light away is black over the scene here, as strong as its brightest color.
        Blend::Take => texels.iter_mut().for_each(|t| *t = [0, 0, 0, (u16::from(t[0].max(t[1]).max(t[2])) * u16::from(t[3]) / 255) as u8]),
        // shortcut: a vertex's own alpha weakens this instead of strengthening it, when an arena has one that varies.
        Blend::Dim => texels.iter_mut().for_each(|t| *t = [0, 0, 0, 255 - t[3]]),
        // Hard-edged leaves and railings hide what is behind them; anything softer, fading, moving or without depth of its
        // own does not.
        Blend::Cover => {
            let soft = texels.iter().filter(|t| (32..224).contains(&t[3])).count() * 4 > texels.len();
            let fades = vertices.iter().any(|v| v.color[3] < 0.95);
            if flags & 2 == 0 && motion.is_none() && !soft && !fades {
                return None;
            }
        }
        Blend::Solid | Blend::Shine => return None,
    }
    Some((Surface::Translucent, cell))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_blend_equation_decides_how_a_surface_is_drawn() {
        let solid = [Vertex { color: [1.; 4], ..Default::default() }];
        let leaf = [[90, 80, 70, 255], [90, 80, 70, 0]].concat();
        let on = |blend, flags, motion, rgba: &mut [u8]| layer(blend, flags, motion, rgba, &solid);
        assert!(on(Blend::Cover, 4, None, &mut leaf.clone()).is_none());
        assert!(on(Blend::Solid, 4, None, &mut leaf.clone()).is_none());
        assert_eq!(on(Blend::Cover, 6, None, &mut leaf.clone()), Some((Surface::Translucent, [1.; 4])));
        assert_eq!(on(Blend::Cover, 4, None, &mut [9, 9, 9, 100]), Some((Surface::Translucent, [1.; 4])));
        assert!(layer(Blend::Cover, 4, None, &mut leaf.clone(), &[Vertex::default()]).is_some(), "it fades out");
        assert_eq!(on(Blend::Add, 6, Some(Motion::Sheet([8, 4], 20.)), &mut leaf.clone()), Some((Surface::Additive, [8., 4., 3., 1.])));
        let mut taken = [200, 100, 50, 255];
        on(Blend::Take, 4, None, &mut taken);
        assert_eq!(taken, [0, 0, 0, 200]);
        let mut dimmed = [200, 100, 50, 55];
        on(Blend::Dim, 6, None, &mut dimmed);
        assert_eq!(dimmed, [0, 0, 0, 200]);
    }
    #[test]
    fn the_early_arena_s_walls_are_solid() {
        let wall = |arena| [Vertex { color: (Vec4::new(1., 1., 1., 0.5) * strength(arena, Some(26), Some(Blend::Cover))).to_array(), ..Default::default() }];
        assert!(layer(Blend::Cover, 0, None, &mut [90, 80, 70, 255], &wall(0)).is_none());
        assert!(layer(Blend::Cover, 0, None, &mut [90, 80, 70, 255], &wall(104)).is_some());
        assert_eq!(strength(0, Some(26), Some(Blend::Solid)), Vec4::ONE);
    }
    #[test]
    fn torch_fill_is_continuous_and_follows_the_shared_hall() {
        for tick in 0..240 {
            assert_eq!(flame_light(20, tick), 0.);
            let hall = flame_light(302, tick);
            assert!((0.0..0.09).contains(&hall));
            assert_eq!(flame_light(316, tick), hall);
            assert!((flame_light(302, tick + 1) - hall).abs() < 0.012);
        }
        assert_ne!(flame_light(76, 0), flame_light(76, 9));
    }
}
