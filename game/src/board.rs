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

pub struct Letters {
    sheet: Texture,
    gold: Texture,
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
        let mut gold = font::sheet(&tables, 14).ok()?;
        // (the names' tint, brighter than the whole)
        for texel in gold.as_chunks_mut::<4>().0 {
            for c in &mut texel[..2] {
                *c = (u32::from(*c) * 0x99 / 0x80).min(255) as u8;
            }
        }
        Some(Self {
            gold: Texture::new(font::SHEET_SIZE, true, &gold),
            sheet: Texture::new(font::SHEET_SIZE, true, &fonts.sheet),
            buttons: Texture::new([*w, *h], true, buttons),
            faces: fonts.faces,
            names,
        })
    }
}
fn name(tables: &[u8], id: usize) -> Option<String> {
    let at = NAMES + 4 * id;
    let at = u32::from_le_bytes(tables.get(at..at + 4)?.try_into().ok()?) as usize;
    let text = tables.get(at.checked_sub(TABLES.start)?..)?;
    Some(std::str::from_utf8(&text[..text.iter().position(|&b| b == 0)?]).ok()?.to_owned())
}

/// A letter (`\u{1}` and `\u{3}`: the arrows right and left, `\u{2}`: the title's numeral, `\u{4}`: no limit), or how far `$l`, `$r`, `$u` and `$d` move the pen.
#[derive(Debug, PartialEq)]
enum Step {
    Letter(u8),
    Move(f32, f32),
}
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
        let screen = p.screen;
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
        let (id, size) = self.art.picture(self.root, record, 0, index)?;
        self.p.image(id, self.rect(r), part(size, from), tint);
        Ok(())
    }
    pub fn light(&mut self, record: usize, index: usize, r: [f32; 4], from: [f32; 4], tint: C) -> Result<()> {
        let (id, size) = self.art.picture(self.root, record, 0, index)?;
        self.p.light(id, self.rect(r), part(size, from), tint);
        Ok(())
    }
    /// A picture of the portrait bank.
    pub fn tile(&mut self, index: usize, r: [f32; 4], tint: C) -> Result<()> {
        let (id, size) = self.art.picture(self.root, 5, 2, index)?;
        self.p.image(id, self.rect(r), part(size, [0., 0., 64., 64.]), tint);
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
    /// The window of the original's boxes: white edge, black to dark blue.
    pub fn window(&mut self, [x, y, right, bottom]: [f32; 4]) {
        self.fill([x - 1., y - 1., right + 2., bottom + 2.], flat(0x66, 0x66, 0x66, 0x33));
        self.fill([x, y, right + 1., bottom + 1.], C::WHITE);
        let inner = [x + 2., y + 2., right - 1., bottom - 1.];
        self.fill(inner, C::BLACK);
        self.fade(inner, false, flat(0, 0x13, 0x59, 0x80));
    }
    fn width(&self, face: usize, scale: f32, text: &str) -> f32 {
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
        self.write(face, across, at, scale, color, text, false);
    }
    fn write(&self, face: usize, across: i8, [x, y]: [f32; 2], scale: f32, color: C, text: &str, gold: bool) {
        let Some(l) = self.art.letters() else {
            let align = [Align2::LEFT_TOP, Align2::CENTER_TOP, Align2::RIGHT_TOP][(across + 1) as usize];
            self.p.text(self.rect([x, y, x, y]).min, align, plain(text), FontId::proportional(size(face, scale) * self.scale[1]), color);
            return;
        };
        let width = self.width(face, scale, text);
        let (mut x, mut y) = (x - width * f32::from(across + 1) * 0.5, y);
        let Face { cell: [w, h], glyphs } = &l.faces[face];
        let (w, h) = (f32::from(*w), f32::from(*h));
        for step in steps(text) {
            match step {
                Step::Move(dx, dy) => (x, y) = (x + dx * scale, y + dy * scale),
                Step::Letter(b) => {
                    let g = &glyphs[b as usize];
                    if let Some([u, v]) = g.at {
                        let left = x - f32::from(g.left) * scale;
                        let [u, v] = [u, v].map(f32::from);
                        self.p.image(if gold { &l.gold } else { &l.sheet }.id(), self.rect([left, y, left + w * scale, y + h * scale]), part(font::SHEET_SIZE, [u, v, u + w, v + h]), color);
                    }
                    x += f32::from(g.width) * scale;
                }
            }
        }
    }
    /// Lines of the small letters.
    pub fn lines(&self, [x, y]: [f32; 2], step: f32, color: C, text: &str) {
        for (i, line) in text.lines().enumerate() {
            self.text(SMALL, -1, [x, y + step * i as f32], 1., color, line);
        }
    }
    /// The scale, no more than `scale`, at which a name is no wider than `width`.
    pub fn fitting(&self, fighter: usize, fallback: &str, scale: f32, width: f32) -> f32 {
        scale.min(width / self.width(TITLE, 1., self.written(fighter, fallback)))
    }
    fn written<'s>(&'s self, fighter: usize, fallback: &'s str) -> &'s str {
        self.art.letters().and_then(|l| l.names.get(fighter)).filter(|n| !n.is_empty()).map_or(fallback, String::as_str)
    }
    /// A fighter's name in the title letters, gold on its shadow.
    pub fn name(&self, across: i8, [x, y]: [f32; 2], scale: f32, fighter: usize, fallback: &str) {
        let text = self.written(fighter, fallback);
        self.text(TITLE, across, [x + 3., y + 4.], scale, tone(0x19, 0x19, 0, 0x6c), text);
        let color = if self.art.letters().is_some() { C::WHITE } else { tone(0x80, 0x6c, 0x43, 0x80) };
        self.write(TITLE, across, [x, y], scale, color, text, true);
    }
    /// A button of the pad (0 square, 1 triangle, 2 cross).
    pub fn button(&self, which: usize, [x, y]: [f32; 2]) {
        let Some(l) = self.art.letters() else { return };
        let u = [43., 64., 85.][which];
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
