//! What the original's menus are drawn with: its board of 640 x 448 on a 4:3 picture, its letters, frames and gradients.
//! Colors are the PS2's, where 0x80 is the whole.
use super::hud::Art;
use anyhow::{Context, Result};
use kumite_sdk::ui::{pos2, vec2, Align2, Color32 as C, FontId, Painter, Pos2, Rect, Texture, TextureId};
use ok_soulcalibur2_converter::{
    archive::sections,
    font::{self, Face},
    pack::TABLES,
    texture, FIGHTER_IDS,
};
use std::path::Path;

pub const SMALL: usize = 0;
pub const MIDDLE: usize = 1;
pub const TITLE: usize = 2;
/// The names as the title letters write them, by the disc's fighter numbers.
const NAMES: usize = 0x3ff070 - TABLES.start;

pub fn tone(r: u8, g: u8, b: u8, a: u8) -> C {
    let [r, g, b, a] = [r, g, b, a].map(|v| v.saturating_mul(2).saturating_add(v >> 7));
    C::from_rgba_unmultiplied(r, g, b, a)
}
/// A colour of the PS2's without a picture: only its alpha has 0x80 as the whole.
pub fn flat(r: u8, g: u8, b: u8, a: u8) -> C {
    C::from_rgba_unmultiplied(r, g, b, (u32::from(a) * 255 / 0x80).min(255) as u8)
}

/// Colourings of the letters: white, red, slate, rose, gold and orange, and the names' gold.
pub const WHITE: usize = 0;
pub const RED: usize = 2;
pub const SLATE: usize = 8;
const CRIMSON: usize = 9;
pub const ROSE: usize = 10;
pub const GOLDEN: usize = 14;
pub const ORANGE: usize = 15;
const GOLD: usize = 16;
/// How letters are drawn. `add`: as light.
#[derive(Clone, Copy)]
pub struct Style {
    pub face: usize,
    pub scale: [f32; 2],
    pub ink: usize,
    pub color: C,
    pub add: bool,
}
/// A message in the middle: `y` its center, `grow` per tick, `stretch` how much wider still it comes in, `drift` how far it
/// goes down as it grows.
#[derive(Clone, Copy, Default)]
pub struct Shout {
    pub y: f32,
    pub ink: usize,
    pub grow: f32,
    pub stretch: f32,
    pub drift: f32,
}

pub struct Letters {
    tables: Vec<u8>,
    /// By colouring, the last being the names' gold.
    inks: [std::cell::OnceCell<Option<Texture>>; GOLD + 1],
    buttons: Texture,
    faces: [Face; 3],
    names: Vec<String>,
}
impl Letters {
    /// None: the pack was made before it held them.
    pub fn read(root: &Path) -> Option<Self> {
        let tables = kumite_fs::read(&root.join("tables.bin")).ok()?;
        let fonts = font::read(&tables).map_err(|e| kumite_sdk::log(&format!("letters: {e:#}"))).ok()?;
        let (w, h, buttons) = &fonts.buttons;
        let names = FIGHTER_IDS.iter().map(|&id| name(&tables, id as usize).unwrap_or_default()).collect();
        Some(Self { inks: Default::default(), buttons: Texture::new([*w, *h], true, buttons), faces: fonts.faces, names, tables })
    }
    fn ink(&self, ink: usize) -> Option<&Texture> {
        let sheet = || {
            let mut sheet = font::sheet(&self.tables, if ink == GOLD { 14 } else { ink }).ok()?;
            if ink == GOLD {
                // (the names' tint, brighter than the whole)
                for texel in sheet.as_chunks_mut::<4>().0 {
                    for c in &mut texel[..2] {
                        *c = (u32::from(*c) * 0x99 / 0x80).min(255) as u8;
                    }
                }
            }
            Some(Texture::new(font::SHEET_SIZE, true, &sheet))
        };
        self.inks[ink].get_or_init(sheet).as_ref()
    }
}
fn name(tables: &[u8], id: usize) -> Option<String> {
    let at = NAMES + 4 * id;
    let at = u32::from_le_bytes(tables.get(at..at + 4)?.try_into().ok()?) as usize;
    let text = tables.get(at.checked_sub(TABLES.start)?..)?;
    Some(std::str::from_utf8(&text[..text.iter().position(|&b| b == 0)?]).ok()?.to_owned())
}

/// A letter (`\u{1}` and `\u{3}`: the arrows right and left, `\u{2}`: the title's numeral, `\u{4}`: no limit, `\u{5}`: a note), or how far `$l`, `$r`, `$u` and `$d` move the pen.
#[derive(Debug, PartialEq)]
enum Step {
    Letter(u8),
    Move(f32, f32),
}
/// `\u{1a}` to `\u{1d}`: the fighting buttons G, A, B and K of the middle face.
const BUTTONS: [u8; 4] = [5, 6, 7, 8];
fn steps(text: &str) -> Vec<Step> {
    let b = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let digits = b[i + 1..].iter().skip(1).take_while(|c| c.is_ascii_digit()).count();
        if b[i] == b'$' && digits > 0 {
            let n = text[i + 2..i + 2 + digits].parse::<f32>().unwrap_or_default();
            out.push(match b[i + 1] {
                b'l' => Step::Move(-n, 0.),
                b'r' => Step::Move(n, 0.),
                b'u' => Step::Move(0., -n),
                b'd' => Step::Move(0., n),
                _ => Step::Move(0., 0.),
            });
            i += 2 + digits;
        } else {
            out.extend(
                match b[i] {
                    1 => &[0x96],
                    3 => &[0x94],
                    5 => &[0xb5],
                    6 => &[0x93],
                    7 => &[0x92],
                    0x1a..=0x1d => &BUTTONS[b[i] as usize - 0x1a..][..1],
                    4 => &[0x90, 0x91][..],
                    _ => &b[i..=i],
                }
                .iter()
                .map(|&b| Step::Letter(b)),
            );
            i += 1;
        }
    }
    out
}

pub struct Board<'a> {
    pub p: &'a Painter,
    pub art: &'a mut Art,
    root: &'a Path,
    scale: [f32; 2],
    origin: Pos2,
}
impl<'a> Board<'a> {
    pub fn new(p: &'a Painter, art: &'a mut Art, root: &'a Path) -> Self {
        Self::within(p, art, root, p.screen)
    }
    pub fn within(p: &'a Painter, art: &'a mut Art, root: &'a Path, screen: Rect) -> Self {
        let height = screen.height().min(screen.width() * 0.75);
        art.write(root);
        let origin = screen.center() - vec2(height * 4. / 3., height) * 0.5;
        Self { p, art, root, scale: [height * 4. / 3. / 640., height / 448.], origin }
    }
    /// How far the window reaches past the board, left and above, in its units.
    pub fn beyond(&self) -> [f32; 2] {
        let d = self.origin - self.p.screen.min;
        [d.x / self.scale[0], d.y / self.scale[1]]
    }
    pub fn rect(&self, [x, y, right, bottom]: [f32; 4]) -> Rect {
        let at = |x: f32, y: f32| self.origin + vec2(x * self.scale[0], y * self.scale[1]);
        Rect::from_min_max(at(x, y), at(right, bottom))
    }
    pub fn fill(&self, r: [f32; 4], color: C) {
        self.p.rect_filled(self.rect(r), 0., color);
    }
    /// `from`: texels, its sides swapped for a mirrored picture.
    pub fn image(&mut self, record: usize, index: usize, r: [f32; 4], from: [f32; 4], tint: C) -> Result<()> {
        self.picture([record, 0, index], r, from, tint)
    }
    /// A picture by its record, section and number.
    pub fn picture(&mut self, [record, section, index]: [usize; 3], r: [f32; 4], from: [f32; 4], tint: C) -> Result<()> {
        let (id, size) = self.art.picture(self.root, record, section, index)?;
        self.p.image(id, self.rect(r), part(size, from), tint);
        Ok(())
    }
    pub fn light(&mut self, record: usize, index: usize, r: [f32; 4], from: [f32; 4], tint: C) -> Result<()> {
        let (id, size) = self.art.picture(self.root, record, 0, index)?;
        self.p.light(id, self.rect(r), part(size, from), tint);
        Ok(())
    }
    /// A picture (its record and number) as large as it is, or as `size`, as far as it lies within `clip`.
    pub fn piece(&mut self, (record, index): (usize, usize), [x, y]: [f32; 2], size: Option<[f32; 2]>, clip: [f32; 4], tint: C) -> Result<()> {
        let (id, texels) = self.art.picture(self.root, record, 0, index)?;
        let [w, h] = size.unwrap_or(texels.map(|v| v as f32));
        let [left, top, right, bottom] = [x.max(clip[0]), y.max(clip[1]), (x + w).min(clip[2]), (y + h).min(clip[3])];
        if left < right && top < bottom {
            let from = Rect::from_min_max(pos2((left - x) / w, (top - y) / h), pos2((right - x) / w, (bottom - y) / h));
            self.p.image(id, self.rect([left, top, right, bottom]), from, tint);
        }
        Ok(())
    }
    /// A picture of the portrait bank.
    pub fn tile(&mut self, index: usize, r: [f32; 4], tint: C) -> Result<()> {
        let (id, size) = self.art.picture(self.root, 5, 2, index)?;
        self.p.image(id, self.rect(r), part(size, [0., 0., 64., 64.]), tint);
        Ok(())
    }
    /// The small portrait of a mission's fight, whose crop is fitted to a film of it.
    pub fn face(&mut self, index: usize, r: [f32; 4], mirror: bool) -> Result<()> {
        let (id, size) = self.art.picture(self.root, 5, 2, index)?;
        self.p.image(id, self.rect(r), part(size, if mirror { [59., 5., 5., 59.] } else { [5., 5., 59., 59.] }), C::WHITE);
        Ok(())
    }
    /// From nothing at the left (`across`) or the top to the color at the other end; backwards with the sides swapped.
    pub fn fade(&mut self, r: [f32; 4], across: bool, color: C) {
        let id = self.art.ramp();
        let [x, y, right, bottom] = r;
        let area = self.rect([x.min(right), y.min(bottom), x.max(right), y.max(bottom)]);
        let (from, to) = if across && x < right || !across && y < bottom { (0.01, 0.99) } else { (0.99, 0.01) };
        let uv = Rect::from_min_max(pos2(from, 0.5), pos2(to, 0.5));
        let [a, b, c, d] = [area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom()];
        self.p.quad(id, if across { [a, b, c, d] } else { [a, d, c, b] }, uv, color);
    }
    /// `fade` across, as light.
    pub fn glow(&mut self, [x, y, right, bottom]: [f32; 4], color: C) {
        let id = self.art.ramp();
        let (from, to) = if x < right { (0.01, 0.99) } else { (0.99, 0.01) };
        self.p.light(id, self.rect([x.min(right), y, x.max(right), bottom]), Rect::from_min_max(pos2(from, 0.), pos2(to, 1.)), color);
    }
    /// `color` coming from nothing at the left to whole at the right; backwards with the sides swapped.
    pub fn dim(&self, [x, y, right, bottom]: [f32; 4], color: C) {
        for i in 0..16 {
            let at = |i: i32| x + (right - x) * i as f32 / 16.;
            let (a, b) = (at(i), at(i + 1));
            self.fill([a.min(b), y, a.max(b), bottom], color.gamma_multiply((i as f32 + 0.5) / 16.));
        }
    }
    /// The window of the original's boxes: white edge, black to dark blue.
    pub fn window(&mut self, [x, y, right, bottom]: [f32; 4]) {
        self.fill([x - 1., y - 1., right + 2., bottom + 2.], flat(0x66, 0x66, 0x66, 0x33));
        self.fill([x, y, right + 1., bottom + 1.], C::WHITE);
        let inner = [x + 2., y + 2., right - 1., bottom - 1.];
        self.fill(inner, C::BLACK);
        self.fade(inner, false, flat(0, 0x13, 0x59, 0x80));
    }
    pub fn width(&self, face: usize, scale: f32, text: &str) -> f32 {
        let Some(l) = self.art.letters() else {
            // (the font's size makes its capitals as high as the original's)
            return kumite_sdk::text_width(&plain(text), size(face, scale) * self.scale[1]) / self.scale[0];
        };
        steps(text)
            .iter()
            .map(|s| {
                if let Step::Letter(b) = s {
                    f32::from(l.faces[face].glyphs[*b as usize].width)
                } else if let Step::Move(x, _) = s {
                    *x
                } else {
                    0.
                }
            })
            .sum::<f32>()
            * scale
    }
    /// `x`: the line's left, center or right (`across` -1, 0, 1); `y`: its letters' top.
    pub fn text(&self, face: usize, across: i8, at: [f32; 2], scale: f32, color: C, text: &str) {
        self.write(across, at, Style { face, scale: [scale; 2], ink: WHITE, color, add: false }, text);
    }
    pub fn write(&self, across: i8, [x, y]: [f32; 2], style: Style, text: &str) {
        let Style { face, scale: [sx, sy], ink, color, add } = style;
        let Some((l, sheet)) = self.art.letters().and_then(|l| Some((l, l.ink(ink)?))) else {
            let align = [Align2::LEFT_TOP, Align2::CENTER_TOP, Align2::RIGHT_TOP][(across + 1) as usize];
            let shade = match ink {
                RED => tone(0x70, 0x18, 0x18, 0x80),
                SLATE => tone(0x58, 0x62, 0x78, 0x80),
                ROSE => tone(0x68, 0x48, 0x48, 0x80),
                GOLDEN | GOLD => tone(0x80, 0x6c, 0x43, 0x80),
                ORANGE => tone(0x78, 0x40, 0x20, 0x80),
                _ => color,
            };
            let shade = if ink == WHITE { color } else { shade.gamma_multiply(f32::from(color.a()) / 255.) };
            self.p.text(self.rect([x, y, x, y]).min, align, plain(text), FontId::proportional(size(face, sy) * self.scale[1]), shade);
            return;
        };
        let width = self.width(face, sx, text);
        let (mut x, mut y) = (x - width * f32::from(across + 1) * 0.5, y);
        let Face { cell: [w, h], glyphs } = &l.faces[face];
        let (w, h) = (f32::from(*w), f32::from(*h));
        for step in steps(text) {
            match step {
                Step::Move(dx, dy) => (x, y) = (x + dx * sx, y + dy * sy),
                Step::Letter(b) => {
                    let g = &glyphs[b as usize];
                    if let Some([u, v]) = g.at {
                        let left = x - f32::from(g.left) * sx;
                        let [u, v] = [u, v].map(f32::from);
                        let (to, from) = (self.rect([left, y, left + w * sx, y + h * sy]), part(font::SHEET_SIZE, [u, v, u + w, v + h]));
                        if add {
                            self.p.light(sheet.id(), to, from, color);
                        } else {
                            self.p.image(sheet.id(), to, from, color);
                        }
                    }
                    x += f32::from(g.width) * sx;
                }
            }
        }
    }
    /// Letters of the middle face by their numbers there, each in a cell of its own and three quarters as big with
    /// `true`; `fallback` without them. How wide they are.
    pub fn cells(&self, [x, y]: [f32; 2], letters: &[(u8, bool)], fallback: &str) -> f32 {
        let Some((l, sheet)) = self.art.letters().and_then(|l| Some((l, l.ink(WHITE)?))) else {
            self.text(MIDDLE, -1, [x, y], 1., C::WHITE, fallback);
            return self.width(MIDDLE, 1., fallback);
        };
        let Face { cell, glyphs } = &l.faces[MIDDLE];
        let [w, h] = cell.map(f32::from);
        let mut pen = 0.;
        for &(b, small) in letters {
            let scale = if small { 0.75 } else { 1. };
            if let Some([u, v]) = glyphs[b as usize].at.map(|at| at.map(f32::from)) {
                let (x, y) = (x + pen, y + (h - 4.) * (1. - scale));
                self.p.image(sheet.id(), self.rect([x, y, x + w * scale, y + h * scale]), part(font::SHEET_SIZE, [u, v, u + w, v + h]), C::WHITE);
            }
            pen += (w - 1.) * scale;
        }
        pen
    }
    /// A sign of the letters' sheet, `cell` its place there.
    pub fn mark(&self, [u, v]: [f32; 2], [x, y]: [f32; 2], color: C) {
        if let Some(sheet) = self.art.letters().and_then(|l| l.ink(WHITE)) {
            self.p.image(sheet.id(), self.rect([x, y, x + 39., y + 21.]), part(font::SHEET_SIZE, [u, v, u + 38., v + 20.]), color);
        }
    }
    /// Namco's sign, six letters of the sheet, `y` their top.
    pub fn namco(&self, y: f32) {
        if let Some(sheet) = self.art.letters().and_then(|l| l.ink(CRIMSON)) {
            for (i, x) in [237.5, 268.5, 306.5, 343.5, 374.5, 397.5].into_iter().enumerate() {
                let y = if i == 5 { y - 2. } else { y };
                let u = 11.5 + 44. * i as f32;
                self.p.image(sheet.id(), self.rect([x, y, x + 43., y + 25.]), part(font::SHEET_SIZE, [u, 669.5, u + 43., 694.5]), C::WHITE);
            }
        }
    }
    /// What `draw` draws, further to the right.
    pub fn shifted(&mut self, x: f32, draw: impl FnOnce(&Self)) {
        let origin = self.origin;
        self.origin.x += x * self.scale[0];
        draw(self);
        self.origin = origin;
    }
    /// A place in the window on the board.
    pub fn at(&self, p: Pos2) -> [f32; 2] {
        let d = p - self.origin;
        [d.x / self.scale[0], d.y / self.scale[1]]
    }
    /// Letters of the small or middle face as wide as each other, as the game writes them in a match.
    pub fn spaced(&self, face: usize, across: i8, [x, y]: [f32; 2], text: &str) {
        let Some(l) = self.art.letters() else {
            return self.text(face, across, [x, y], 1., C::WHITE, text);
        };
        let step = f32::from(l.faces[face].cell[0]) - 1.;
        let left = x - text.len() as f32 * step * f32::from(across + 1) * 0.5;
        for (i, b) in text.bytes().enumerate() {
            self.cell(face, [left + i as f32 * step, y], 1., C::WHITE, b);
        }
    }
    /// One letter as it lies in its cell, `x` and `y` the cell's left and top.
    pub fn cell(&self, face: usize, [x, y]: [f32; 2], scale: f32, color: C, letter: u8) {
        let text = char::from(letter).to_string();
        let Some((l, sheet)) = self.art.letters().and_then(|l| Some((l, l.ink(WHITE)?))) else {
            return self.text(face, 0, [x + 24. * scale, y], scale, color, &text);
        };
        let Face { cell, glyphs } = &l.faces[face];
        let [w, h] = cell.map(f32::from);
        for step in steps(&text) {
            if let Step::Letter(b) = step
                && let Some([u, v]) = glyphs[b as usize].at.map(|at| at.map(f32::from))
            {
                self.p.image(sheet.id(), self.rect([x, y, x + w * scale, y + h * scale]), part(font::SHEET_SIZE, [u, v, u + w, v + h]), color);
            }
        }
    }
    /// Leaning letters of the title around `x`.
    pub fn slanted(&self, [x, y]: [f32; 2], scale: f32, color: C, text: &str) {
        let Some((l, sheet)) = self.art.letters().and_then(|l| Some((l, l.ink(WHITE)?))) else {
            return self.text(TITLE, 0, [x, y], scale, color, text);
        };
        let Face { cell, glyphs } = &l.faces[TITLE];
        let [w, h] = cell.map(f32::from);
        let mut x = x - self.width(TITLE, scale, text) * 0.5;
        for g in text.bytes().map(|b| &glyphs[b as usize]) {
            if let Some([u, v]) = g.at.map(|at| at.map(f32::from)) {
                let r = self.rect([x - f32::from(g.left) * scale, y, x + (w - f32::from(g.left)) * scale, y + h * scale]);
                let lean = vec2(r.height() * 0.15, 0.);
                let corners = [r.left_top() + lean, r.right_top() + lean, r.right_bottom() - lean, r.left_bottom() - lean];
                self.p.quad(sheet.id(), corners, part(font::SHEET_SIZE, [u, v, u + w, v + h]), color);
            }
            x += f32::from(g.width) * scale;
        }
    }
    /// A light that thins out from its middle.
    pub fn blot(&mut self, r: [f32; 4], color: C) {
        let id = self.art.blot();
        self.p.light(id, self.rect(r), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), color);
    }
    /// A message `age` ticks after it came and, once it leaves, `gone` ticks after that.
    pub fn shout(&self, text: &str, s: Shout, age: f32, gone: f32) {
        if age <= 0. || gone >= 12. {
            return;
        }
        let wave = |turns: f32| 1. + (turns * std::f32::consts::TAU).sin();
        let draw = |scale: [f32; 2], y: f32, alpha: f32, add: bool| {
            let style = Style { face: TITLE, scale, ink: s.ink, color: C::WHITE.gamma_multiply(alpha), add };
            self.write(0, [320., y - 22. * scale[1]], style, text);
        };
        let (near, solid) = ((age / 12.).min(1.), ((age - 12.) / 20.).clamp(0., 1.));
        let grown = 4. * (s.grow * (age - 12.)).clamp(0., 0.03);
        if gone > 0. {
            let more = grown + 2. * wave(0.75 + gone / 48.);
            draw([1. + more; 2], s.y + s.drift * more, wave(0.5 + gone / 48.), true);
            return;
        }
        if solid < 1. {
            let (far, swell) = (1. - near, 1. + 0.25 * wave(0.75 + 0.25 * solid));
            draw([far * (4. + s.stretch) + swell, far * 4. + swell], s.y, near * (1. - solid), true);
        }
        if solid > 0. {
            draw([1. + grown; 2], s.y + s.drift * grown, solid, false);
        }
    }
    /// Lines of the small letters.
    pub fn lines(&self, [x, y]: [f32; 2], step: f32, color: C, text: &str) {
        for (i, line) in text.lines().enumerate() {
            self.text(SMALL, -1, [x, y + step * i as f32], 1., color, line);
        }
    }
    /// Centred lines of the small letters with the buttons as signs (`$m`…`$s`).
    pub fn taught(&self, y: f32, color: C, text: &str) {
        for (i, line) in text.lines().enumerate() {
            let parts: Vec<_> = line
                .split('$')
                .map(|p| match p.strip_prefix('m') {
                    Some(keys) => (MIDDLE, keys.chars().map(|k| char::from(k as u8 + 0x15)).collect()),
                    None => (SMALL, p.strip_prefix('s').unwrap_or(p).to_owned()),
                })
                .collect();
            let mut x = 320. - parts.iter().map(|(face, p)| self.width(*face, 1., p)).sum::<f32>() * 0.5;
            for (face, p) in &parts {
                self.text(*face, -1, [x, y + 20. * i as f32 - if *face == MIDDLE { 3. } else { 0. }], 1., color, p);
                x += self.width(*face, 1., p);
            }
        }
    }
    /// Lines of the small letters whose colours change within: `#1` yellow, `#2` orange, `#0` back to `color`.
    pub fn coded(&self, [x, y]: [f32; 2], step: f32, color: C, text: &str) {
        let mut ink = color;
        for (i, line) in text.lines().enumerate() {
            let mut pen = x;
            for (j, part) in line.split('#').enumerate() {
                let code = part.as_bytes().first().filter(|c| j > 0 && c.is_ascii_digit());
                ink = match code {
                    Some(b'1') => tone(0x80, 0x80, 0, 0x80),
                    Some(b'2') => tone(0x80, 0x4c, 0x0c, 0x80),
                    Some(_) => color,
                    None => ink,
                };
                let part = &part[usize::from(code.is_some())..];
                self.text(SMALL, -1, [pen, y + step * i as f32], 1., ink, part);
                pen += self.width(SMALL, 1., part);
            }
        }
    }
    /// The scale, no more than `scale`, at which a name is no wider than `width`.
    pub fn fitting(&self, fighter: usize, fallback: &str, scale: f32, width: f32) -> f32 {
        scale.min(width / self.width(TITLE, 1., self.written(fighter, fallback)))
    }
    pub fn written<'s>(&'s self, fighter: usize, fallback: &'s str) -> &'s str {
        self.art.letters().and_then(|l| l.names.get(fighter)).filter(|n| !n.is_empty()).map_or(fallback, String::as_str)
    }
    /// A fighter's name in the title letters, gold on its shadow.
    pub fn name(&self, across: i8, [x, y]: [f32; 2], scale: f32, fighter: usize, fallback: &str) {
        let text = self.written(fighter, fallback);
        self.text(TITLE, across, [x + 3., y + 4.], scale, tone(0x19, 0x19, 0, 0x6c), text);
        self.write(across, [x, y], Style { face: TITLE, scale: [scale; 2], ink: GOLD, color: C::WHITE, add: false }, text);
    }
    /// A button of the pad (0 square, 1 triangle, 2 cross, 3 start).
    pub fn button(&self, which: usize, [x, y]: [f32; 2]) {
        let Some(l) = self.art.letters() else { return };
        let u = [43., 64., 85., 1.][which];
        self.p.image(l.buttons.id(), self.rect([x, y, x + 21., y + 21.]), part(l.buttons.size(), [u, 1., u + 21., 22.]), C::WHITE);
    }
    /// The foot of a menu: what the choice does, and the buttons.
    pub fn foot(&self, help: &str, confirm: bool) {
        let (top, y) = if help.contains('\n') { (382., 404.) } else { (396., 397.) };
        self.lines([20., top], 16., C::WHITE, help);
        if confirm {
            self.button(2, [455.5, y - 1.5]);
            self.text(SMALL, -1, [476., y], 1., C::WHITE, "Confirm");
        }
        self.button(1, [552.5, y - 1.5]);
        self.text(SMALL, -1, [571., y], 1., C::WHITE, "Back");
    }
}
fn size(face: usize, scale: f32) -> f32 {
    [16., 21., 46.][face] * scale
}
fn plain(text: &str) -> String {
    steps(text)
        .iter()
        .filter_map(|s| match s {
            Step::Letter(0x96) => Some('›'),
            Step::Letter(0x94) => Some('‹'),
            Step::Letter(0x90) => Some('∞'),
            Step::Letter(0x91) => None,
            Step::Letter(b @ 5..=8) => Some(['G', 'A', 'B', 'K'][*b as usize - 5]),
            Step::Letter(0xb5) => Some('♪'),
            Step::Letter(2) => Some('Ⅱ'),
            Step::Letter(b) => Some(char::from(*b)),
            Step::Move(..) => None,
        })
        .collect()
}
fn part([w, h]: [u32; 2], [x, y, right, bottom]: [f32; 4]) -> Rect {
    Rect::from_min_max(pos2(x / w as f32, y / h as f32), pos2(right / w as f32, bottom / h as f32))
}

/// A picture of an interface record.
pub fn decode(root: &Path, record: usize, section: usize, index: usize) -> Result<([u32; 2], Vec<u8>)> {
    let bytes = super::data::record(root, 2, record)?;
    let parts = sections(&bytes);
    let bank = texture::textures(parts.get(section).context("missing interface section")?)?;
    let t = bank.iter().find(|t| t.index == index).with_context(|| format!("missing picture {record}/{section}/{index}"))?;
    Ok(([t.w, t.h], t.decode()))
}
pub type Shown = (TextureId, [u32; 2]);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pair_spacing_moves_the_pen_and_is_not_written() {
        assert_eq!(steps("T$l12A$u1$"), [Step::Letter(b'T'), Step::Move(-12., 0.), Step::Letter(b'A'), Step::Move(0., -1.), Step::Letter(b'$')]);
        assert_eq!(plain("S$l4E$l4$d1U$u1N$l3G $l4MINA"), "SEUNG MINA");
        assert_eq!(tone(0x80, 0x40, 0, 0x80), C::from_rgb(255, 128, 0));
    }
}
