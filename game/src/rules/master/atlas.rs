//! Where the chapters and stages lie on Weapon Master's maps, how they are joined, and the ranks.
use super::{chapter, number, PLACES, START};
use ok_soulcalibur2_converter::pack::TABLES;

const WAYS: usize = 4;
const STAGES: usize = 0x449ad8;
const CHAPTERS: usize = 0x44a8d8;
const RANKS: usize = 0x44acb0;
const NAMES: usize = 0x44ae50;
const TITLES: usize = 0x44aff0;
const CAST: usize = 0x44b190;
const ROLES: usize = 103;
/// The experience each level takes; the program writes the list as it starts, so no pak holds it.
const LEVELS: [u32; 98] = [
    0, 1500, 2500, 3500, 4500, 6000, 8000, 10000, 12000, 14000, 16000, 19000, 21000, 23000, 25000, 27000, 29000, 32000, 34000, 36000, 38000, 41000, 44000, 47000, 50000, 53000, 56000, 59000, 62000,
    65000, 68000, 71000, 74000, 77000, 80000, 84000, 88000, 92000, 96000, 100_000, 104_000, 108_000, 112_000, 116_000, 120_000, 125_000, 130_000, 135_000, 140_000, 145_000, 150_000, 155_000, 160_000,
    165_000, 170_000, 177_000, 184_000, 191_000, 198_000, 205_000, 212_000, 219_000, 226_000, 233_000, 240_000, 250_000, 260_000, 270_000, 280_000, 290_000, 300_000, 320_000, 340_000, 360_000,
    380_000, 400_000, 500_000, 600_000, 700_000, 800_000, 900_000, 1_000_000, 1_200_000, 1_400_000, 1_600_000, 1_800_000, 2_000_000, 2_300_000, 2_600_000, 2_900_000, 3_200_000, 3_500_000, 4_000_000,
    4_500_000, 5_000_000, 5_500_000, 6_000_000, 7_000_000,
];
pub fn level(xp: u32) -> u32 {
    LEVELS.partition_point(|&least| least <= xp) as u32
}

/// `at`: its middle. `next`: the places up, down, left and right. `bends`: how far a road that starts here runs straight on
/// at its start and before its end.
#[derive(Clone, Copy, Default)]
pub struct Place {
    pub at: [f32; 2],
    pub next: [Option<usize>; WAYS],
    pub bends: [Option<[f32; 2]>; WAYS],
}
/// `window`: the corner of its text.
#[derive(Clone, Copy, Default)]
pub struct Region {
    pub at: [f32; 2],
    pub next: [Option<usize>; WAYS],
    pub window: [f32; 2],
}
/// Who a named opponent is: the original's fighter, their outfit, name and title.
#[derive(Clone, Default)]
pub struct Role {
    pub id: u8,
    pub outfit: u8,
    pub name: String,
    pub title: String,
}
pub struct Atlas {
    pub cast: Vec<Role>,
    pub places: Vec<Place>,
    pub regions: Vec<Region>,
    pub ranks: Vec<String>,
}
impl Atlas {
    /// `tables`: the program's, which paks made earlier are without.
    pub fn read(tables: Option<&[u8]>) -> Self {
        tables.and_then(Self::parse).unwrap_or_else(Self::rows)
    }
    fn parse(tables: &[u8]) -> Option<Self> {
        let bytes = |at: usize, n: usize| tables.get(at.checked_sub(TABLES.start)?..)?.get(..n);
        let half = |at: usize| Some(i16::from_le_bytes(bytes(at, 2)?.try_into().ok()?));
        let word = |at: usize| Some(u32::from_le_bytes(bytes(at, 4)?.try_into().ok()?) as usize);
        let place = |i: usize| {
            let at = STAGES + 224 * chapter(i) + 28 * (number(i) - 1);
            let mut p = Place { at: [f32::from(half(at)?) + 20., f32::from(half(at + 2)?) + 20.], ..Default::default() };
            for way in 0..WAYS {
                let to = bytes(at + 4 + 2 * way, 2)?;
                p.next[way] = START.get(usize::from(to[0])).map(|first| first + usize::from(to[1])).filter(|&n| n < PLACES);
                let bend = [half(at + 12 + 4 * way)?, half(at + 14 + 4 * way)?];
                p.bends[way] = (bend[0] > -1000 && p.next[way].is_some()).then(|| bend.map(f32::from));
            }
            Some(p)
        };
        let region = |i: usize| {
            let at = CHAPTERS + 24 * i;
            let next = bytes(at + 16, 4)?;
            Some(Region {
                at: [word(at + 8)? as f32, word(at + 12)? as f32],
                next: std::array::from_fn(|way| Some(usize::from(next[way])).filter(|&n| n < START.len())),
                window: [f32::from(half(at + 20)?), f32::from(half(at + 22)?)],
            })
        };
        let text = |at: usize| {
            let text = tables.get(word(at)?.checked_sub(TABLES.start)?..)?;
            Some(std::str::from_utf8(&text[..text.iter().position(|&b| b == 0)?]).ok()?.trim().to_owned())
        };
        let role = |i: usize| {
            let who = bytes(CAST + 2 * i, 2)?;
            Some(Role { id: who[0], outfit: who[1], name: text(NAMES + 4 * i)?, title: text(TITLES + 4 * i)? })
        };
        Some(Self {
            cast: (0..ROLES).map(role).collect::<Option<_>>()?,
            places: (0..PLACES).map(place).collect::<Option<_>>()?,
            regions: (0..START.len()).map(region).collect::<Option<_>>()?,
            ranks: (0..LEVELS.len()).map(|i| text(RANKS + 4 * i)).collect::<Option<_>>()?,
        })
    }
    /// Everything in a row, one after the other.
    fn rows() -> Self {
        let beside = |i: usize, n: usize| [None, None, i.checked_sub(1), Some(i + 1).filter(|&next| next < n)];
        let place = |i: usize| Place { at: [100. + 88. * (number(i) - 1) as f32, 250.], next: beside(i, PLACES), ..Default::default() };
        let region = |i: usize| {
            let at = [71. + 70. * (i % 8) as f32, 230. + 76. * (i / 8) as f32];
            Region { at, next: beside(i, START.len()), window: [(at[0] - 84.).clamp(8., 460.), 84.] }
        };
        Self { places: (0..PLACES).map(place).collect(), regions: (0..START.len()).map(region).collect(), ranks: Vec::new(), cast: Vec::new() }
    }
    pub fn rank(&self, level: u32) -> &str {
        self.ranks.get(level as usize - 1).map_or("", String::as_str)
    }
}

/// A road's points from one place's edge to another's; `ways`: the sides it leaves and arrives at, as in `Place::next`.
pub fn road(ends: [[f32; 2]; 2], ways: [usize; 2], bends: [f32; 2]) -> Vec<[f32; 2]> {
    let [[first, second], [last, third]] = [0, 1].map(|i| {
        let ([x, y], [dx, dy]) = (ends[i], [[0., -1.], [0., 1.], [-1., 0.], [1., 0.]][ways[i]]);
        let edge = [x + dx * 20., y + dy * 20.];
        [edge, if dx == 0. { [edge[0], edge[1] + bends[i]] } else { [edge[0] + bends[i], edge[1]] }]
    });
    let turns = [first, second, third, last];
    turns
        .windows(2)
        .flat_map(|leg| {
            let [a, b] = [leg[0], leg[1]];
            let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 14.).ceil().max(1.);
            (0..=n as usize).map(move |i| [0, 1].map(|c| (a[c] + (b[c] - a[c]) * i as f32 / n).trunc()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_take_what_the_original_asks() {
        assert_eq!([0, 1499, 1500, 50000, u32::MAX].map(level), [1, 1, 2, 25, 98]);
        assert!(LEVELS.is_sorted());
    }
    #[test]
    fn a_road_runs_as_filmed() {
        // from Thuban Ferry to the Village of Arche
        let r = road([[132., 156.], [324., 252.]], [3, 2], [48., -48.]);
        assert_eq!((r.len(), r[0], r[4], r[5]), (5 + 9 + 5, [152., 156.], [200., 156.], [200., 156.]));
        assert_eq!((r[6], r[13], r[18]), ([207., 168.], [256., 252.], [304., 252.]));
        // round a corner, in at the foot
        let r = road([[308., 332.], [524., 204.]], [3, 1], [40., 32.]);
        assert_eq!((r[0], r[r.len() - 4], r[r.len() - 1]), ([328., 332.], [524., 256.], [524., 224.]));
    }
    #[test]
    fn without_the_tables_every_place_is_still_reached() {
        let a = Atlas::read(None);
        assert_eq!((a.places.len(), a.regions.len()), (PLACES, 16));
        assert!((1..PLACES).all(|i| a.places[i - 1].next[3] == Some(i) && a.places[i].next[2] == Some(i - 1)));
    }
}
