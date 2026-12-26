//! Weapon Master's opening and ending: the program's own timetables of pictures, texts and fades.
use super::board::{Board, Style, MIDDLE, SMALL, WHITE};
use anyhow::{Context, Result};
use kumite_sdk::ui::Color32 as C;
use ok_soulcalibur2_converter::{archive::sections, pack::TABLES};
use std::{collections::BTreeMap, path::Path};

/// A tale's timetable in the program, its texts among those of `TEXTS`, the records of its pictures, and its last tick.
struct Plan {
    table: usize,
    texts: std::ops::Range<usize>,
    records: &'static [usize],
    end: usize,
}
const PLANS: [Plan; 2] = [Plan { table: 0x454880, texts: 0..6, records: &[201, 202, 203], end: 3960 }, Plan { table: 0x457508, texts: 6..10, records: &[251, STAFF], end: 23580 }];
/// The music of the opening, the ending and the names after it, which begin at this tick.
pub const MUSIC: [usize; 3] = [18, 19, 70];
pub const NAMES: usize = 4080;
const TEXTS: usize = 244;
const STAFF: usize = 64;
/// How many lines a text's numbers leave room for.
const LINES: usize = 12;
/// The names' whole way, which their equal gaps fill.
const WAY: f32 = 8954.;

#[derive(Clone, Copy)]
struct Act {
    what: i32,
    at: usize,
    n: [i32; 3],
    f: [f32; 4],
    /// How deep a new picture is; its way is `drift`.
    drift: [f32; 2],
}
struct Sprite {
    record: usize,
    picture: usize,
    layer: i32,
    depth: f32,
    at: [f32; 2],
    drift: [f32; 2],
    size: Option<[f32; 2]>,
    clip: [f32; 4],
    alpha: f32,
    rate: f32,
    fading: i32,
    /// None: it stays.
    life: Option<i32>,
}
struct Line {
    text: String,
    y: f32,
    since: usize,
    fade: i32,
    life: i32,
}
struct Veil {
    color: [f32; 3],
    since: usize,
    over: i32,
    lifts: bool,
}
pub struct Tale {
    plan: &'static Plan,
    acts: Vec<Act>,
    texts: Vec<Vec<String>>,
    staff: Vec<(u16, String, i32)>,
    gap: f32,
    tick: usize,
    sprites: BTreeMap<i32, Sprite>,
    lines: Vec<Line>,
    veil: Veil,
    clip: [f32; 4],
    layer: (i32, usize),
}
fn acts(tables: &[u8], from: usize) -> Result<Vec<Act>> {
    let mut out = Vec::new();
    for row in tables.get(from - TABLES.start..).context("short tables")?.as_chunks::<44>().0 {
        let word = |i: usize| -> [u8; 4] { std::array::from_fn(|k| row[4 * i + k]) };
        let (n, f) = (|i| i32::from_le_bytes(word(i)), |i| f32::from_le_bytes(word(i)));
        if n(0) == 0xffff {
            return Ok(out);
        }
        anyhow::ensure!((0..12).contains(&n(0)) && n(1) >= 0, "unexpected timetable");
        out.push(Act { what: n(0), at: n(1) as usize, n: [n(2), n(3), n(4)], f: [f(5), f(6), f(7), f(8)], drift: [f(8), f(9)] });
    }
    anyhow::bail!("endless timetable")
}
/// The staff's lines: what kind each is, its text or how far it goes down.
fn staff(data: &[u8]) -> Result<Vec<(u16, String, i32)>> {
    let (mut out, mut rest) = (Vec::new(), data);
    loop {
        let half = |i: usize| -> Result<u16> { Ok(u16::from_le_bytes(rest.get(i..i + 2).context("short staff list")?.try_into()?)) };
        let (kind, length) = (half(0)?, half(2)? as usize);
        if kind == 0xffff {
            return Ok(out);
        }
        let body = rest.get(4..4 + length).context("short staff list")?;
        let text = &body[..body.iter().position(|&b| b == 0).unwrap_or(length)];
        let down = body.first_chunk().map_or(0, |b| i32::from_le_bytes(*b));
        out.push((kind, String::from_utf8_lossy(text).into_owned(), down));
        rest = &rest[4 + length..];
    }
}
/// How far a line goes down. None: an equal gap.
fn down(kind: u16, by: i32) -> Option<f32> {
    Some(match kind {
        0..=5 => 20.,
        9 if by < 0 => 20.,
        9 => by as f32,
        10 => return None,
        12 => 44.,
        13 | 14 => 64.,
        15 => 96.,
        16 | 17 => 128.,
        _ => 0.,
    })
}
/// Two of the kinds take the line after them as their second half.
fn halves(kind: u16) -> usize {
    if matches!(kind, 1 | 2) {
        2
    } else {
        1
    }
}
/// The month and the year `seconds` after 1970 began, as the narrator dates the letter.
fn date(seconds: u64) -> String {
    // (years that begin with March, from the year 0: Hinnant's `civil_from_days`)
    let days = seconds / 86400 + 719_468;
    let of_era = days % 146_097;
    let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let month = (5 * (of_era - (365 * years + years / 4 - years / 100)) + 2) / 153;
    let year = days / 146_097 * 400 + years + u64::from(month > 9);
    format!("{}/{year}", if month > 9 { month - 9 } else { month + 3 })
}
impl Tale {
    /// The files `new` reads.
    pub fn files(root: &Path, which: usize) -> Vec<std::path::PathBuf> {
        let olk = PLANS[which].records.iter().chain([&TEXTS]).map(|n| root.join(format!("olk/2-{n}.bin")));
        olk.chain([root.join("tables.bin")]).collect()
    }
    pub fn new(root: &Path, which: usize) -> Result<Self> {
        let plan = &PLANS[which];
        let acts = acts(&kumite_fs::read(&root.join("tables.bin"))?, plan.table)?;
        let texts = crate::rules::master::strings(&super::data::record(root, 2, TEXTS)?, 10)?;
        let today = date(kumite_sdk::now());
        let texts = texts[plan.texts.clone()].iter().map(|t| t.replace("%d/%d", &today).lines().map(str::to_owned).collect()).collect();
        let staff = if plan.records.contains(&STAFF) { staff(sections(&super::data::record(root, 2, STAFF)?).get(1).context("missing staff list")?)? } else { Vec::new() };
        let (mut taken, mut gaps, mut i) = (0., 0, 0);
        while let Some(&(kind, _, by)) = staff.get(i) {
            match down(kind, by) {
                Some(d) => taken += d,
                None => gaps += 1,
            }
            i += halves(kind);
        }
        let veil = Veil { color: [0.; 3], since: 0, over: 60, lifts: true };
        let gap = ((WAY - taken) / gaps.max(1) as f32).trunc();
        Ok(Self { plan, acts, texts, staff, gap, tick: 0, sprites: BTreeMap::new(), lines: Vec::new(), veil, clip: [0., 0., 640., 448.], layer: (0, 0) })
    }
    fn act(&mut self, a: Act) {
        let sprite = self.sprites.get_mut(&a.n[0]);
        match a.what {
            0 => {
                let (layer, group) = self.layer;
                let Some(&record) = self.plan.records.get(group) else { return };
                self.sprites.insert(
                    a.n[0],
                    Sprite {
                        record,
                        picture: a.n[1] as usize,
                        layer,
                        depth: a.f[2],
                        at: [a.f[0], a.f[1]],
                        drift: a.drift,
                        size: None,
                        clip: self.clip,
                        alpha: 0.,
                        rate: 0.,
                        fading: 0,
                        life: (a.n[2] > 0).then_some(a.n[2]),
                    },
                );
            }
            4 if a.n[1] != 0 => self.veil = Veil { color: [a.f[0], a.f[1], a.f[2]], since: self.tick, over: a.n[2], lifts: a.n[0] == 2 },
            5 => self.layer = (a.n[0], a.n[1] as usize),
            6 => {
                let line = a.n[0] as usize;
                if let Some(text) = self.texts.get(line / LINES).and_then(|t| t.get(line % LINES)).filter(|t| !t.trim().is_empty()) {
                    self.lines.push(Line { text: text.clone(), y: a.f[1], since: self.tick, fade: a.n[1], life: a.n[2] });
                }
            }
            8 => self.clip = a.f,
            11 => {
                self.sprites.remove(&a.n[0]);
            }
            _ => {
                let Some(s) = sprite else { return };
                match a.what {
                    2 => s.picture = a.n[1] as usize,
                    3 => s.drift = [a.f[0], a.f[1]],
                    4 => (s.alpha, s.rate, s.fading) = (a.f[0], (a.f[1] - a.f[0]) / a.n[2].max(1) as f32, a.n[2]),
                    9 => s.size = Some([a.f[0], a.f[1]]),
                    _ => {}
                }
            }
        }
    }
    /// One tick on. True: it is over.
    pub fn step(&mut self) -> bool {
        for i in 0..self.acts.len() {
            if self.acts[i].at == self.tick {
                self.act(self.acts[i]);
            }
        }
        for s in self.sprites.values_mut() {
            s.at = std::array::from_fn(|i| s.at[i] + s.drift[i]);
            if s.fading > 0 {
                (s.alpha, s.fading) = ((s.alpha + s.rate).clamp(0., 1.), s.fading - 1);
            }
            s.life = s.life.map(|l| l - 1);
        }
        self.sprites.retain(|_, s| s.life.is_none_or(|l| l >= 0));
        self.tick += 1;
        let now = self.tick;
        self.lines.retain(|l| now <= l.since + l.life as usize);
        now >= self.plan.end
    }
    pub fn tick(&self) -> usize {
        self.tick
    }
    pub fn paint(&self, b: &mut Board<'_>) -> Result<()> {
        b.p.rect_filled(b.p.screen, 0., C::BLACK);
        let mut order: Vec<_> = self.sprites.values().filter(|s| s.alpha > 0.).collect();
        order.sort_by(|a, b| b.depth.total_cmp(&a.depth).then(a.layer.cmp(&b.layer)));
        for s in order {
            b.piece((s.record, s.picture), s.at, s.size, s.clip, C::WHITE.gamma_multiply(s.alpha))?;
        }
        for l in &self.lines {
            let (age, fade) = ((self.tick - l.since) as f32, l.fade.max(1) as f32);
            let seen = (age / fade).min((l.life as f32 - age) / fade).clamp(0., 1.);
            b.text(MIDDLE, 0, [320., l.y - 10.], 0.8, C::WHITE.gamma_multiply(seen), &l.text);
        }
        if !self.staff.is_empty() && self.tick >= NAMES {
            self.names(b, (self.tick - NAMES) as f32);
        }
        let part = ((self.tick - self.veil.since) as f32 / self.veil.over.max(1) as f32).min(1.);
        let part = if self.veil.lifts { 1. - part } else { part };
        if part > 0. {
            let [r, g, bl] = self.veil.color.map(|c| (c * 255.) as u8);
            b.p.rect_filled(b.p.screen, 0., C::from_rgb(r, g, bl).gamma_multiply(part));
        }
        Ok(())
    }
    /// Those who made it, going up.
    fn names(&self, b: &mut Board<'_>, age: f32) {
        let mut y = 464. - 0.5 * (age - 840.).clamp(0., 17939.);
        if y > 360. && age > 300. {
            const HEAD: &str = "CONGRATULATIONS!!";
            let mut x = 320. - b.width(MIDDLE, 1., HEAD) * 0.5;
            for (i, letter) in HEAD.char_indices() {
                let seen = ((age - 300. - (60 * i / HEAD.len()) as f32) / 16.).clamp(0., 1.);
                let letter = letter.to_string();
                b.write(-1, [x, y - 380.], Style { face: MIDDLE, scale: [1.; 2], ink: 6, color: C::WHITE.gamma_multiply(seen), add: false }, &letter);
                x += b.width(MIDDLE, 1., &letter);
            }
            let flash = (1. - (age - 390.).abs() / 30.).max(0.);
            b.write(0, [320., y - 380.], Style { face: MIDDLE, scale: [1.; 2], ink: WHITE, color: C::WHITE.gamma_multiply(flash), add: true }, HEAD);
        }
        let mut i = 0;
        while let Some((kind, text, by)) = self.staff.get(i)
            && y < 468.
        {
            let next = y + down(*kind, *by).unwrap_or(self.gap);
            if next > 0. {
                let other = self.staff.get(i + 1).map_or("", |s| s.1.as_str());
                // (the shadow's blending is an assumption)
                for (d, color) in [([1., 3.], C::BLACK.gamma_multiply(0.75)), ([0.; 2], C::WHITE)] {
                    let put = |across, x: f32, face, scale, ink, text: &str| {
                        let ink = if color == C::WHITE { ink } else { WHITE };
                        b.write(across, [x + d[0], y + d[1]], Style { face, scale: [scale; 2], ink, color, add: false }, text);
                    };
                    match kind {
                        0 => put(0, 320., SMALL, 1., WHITE, text),
                        1 => {
                            put(-1, 170., SMALL, 1., WHITE, text);
                            put(-1, 320., SMALL, 1., WHITE, other);
                        }
                        2 => {
                            put(0, 200., SMALL, 1., WHITE, text);
                            put(0, 440., SMALL, 1., WHITE, other);
                        }
                        3 => put(0, 320., MIDDLE, 1., WHITE, text),
                        4 => put(0, 320., SMALL, 1., 6, text),
                        5 => put(0, 320., MIDDLE, 0.85, 1, text),
                        12 => {
                            b.namco(y + 8.);
                            break;
                        }
                        _ => {}
                    }
                }
            }
            y = next;
            i += halves(*kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_timetable_ends_with_its_mark() {
        let row = |w: [i32; 3]| w.into_iter().chain([0; 8]).flat_map(i32::to_le_bytes).collect::<Vec<_>>();
        let table = [row([5, 60, 1]), row([0xffff, 0, 0])].concat();
        let read = acts(&table, TABLES.start).unwrap();
        assert!(read.len() == 1 && read[0].what == 5 && read[0].at == 60 && read[0].n[0] == 1);
        assert!(acts(&table[..44], TABLES.start).is_err() && acts(&row([12, 0, 0]), TABLES.start).is_err());
    }
    #[test]
    fn the_letter_is_dated() {
        for (seconds, text) in [(0, "1/1970"), (951_782_400, "2/2000"), (951_868_800, "3/2000"), (1_798_243_200, "12/2026"), (1_798_761_600, "1/2027")] {
            assert_eq!(date(seconds), text);
        }
    }
    #[test]
    fn staff_lines_are_read_by_their_lengths() {
        let data = [&[0, 0, 4, 0][..], b"AB\0x", &[9, 0, 4, 0, 20, 0, 0, 0], &[0xff, 0xff, 0, 0]].concat();
        let read = staff(&data).unwrap();
        assert_eq!((read[0].1.as_str(), down(read[1].0, read[1].2)), ("AB", Some(20.)));
        assert!(staff(&data[..10]).is_err());
    }
    /// Both tales of the disc run to their ends, showing their pictures and every line.
    #[test]
    #[ignore = "requires OK_SC2"]
    fn both_tales_run_to_their_ends() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var("OK_SC2")?);
        for (which, plan) in PLANS.iter().enumerate() {
            let mut tale = Tale::new(&root, which)?;
            let (mut seen, mut said) = (std::collections::BTreeSet::new(), 0);
            loop {
                let over = tale.step();
                seen.extend(tale.sprites.values().filter(|s| s.alpha > 0.).map(|s| (s.record, s.picture)));
                said += tale.lines.iter().filter(|l| l.since + 1 == tale.tick).count();
                if over {
                    break;
                }
            }
            for &(record, picture) in &seen {
                crate::board::decode(&root, record, 0, picture)?;
            }
            assert!(plan.records.iter().all(|r| seen.iter().any(|s| s.0 == *r)));
            assert_eq!((tale.tick, said), (plan.end, tale.texts.iter().flatten().filter(|l| !l.trim().is_empty()).count()));
        }
        Ok(())
    }
}
