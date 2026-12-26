//! A new game of Weapon Master: its name's entry, and the tutorial after the story.
use super::atlas::{foot, heading};
use super::board::{flat, tone, Board, MIDDLE, SMALL, TITLE};
use super::master::Campaign;
use super::menu::{backs, confirms};
use super::Key;
use anyhow::Result;
use kumite_sdk::ui::Color32 as C;

const PICTURES: usize = 197;
const TUTORIAL: usize = 20;
/// The keys as they lie; `\u{5}`: a note. In the column to their right: Back Space, Space, and Enter over two rows.
const ROWS: [&[u8; WIDE]; 4] = [b"ABCDEFGHIJK", b"LMNOPQRSTUV", b"WXYZ&!?.-:'", b"1234567890\x05"];
const WIDE: usize = 11;
pub(super) const LONGEST: usize = 10;

/// What a key of the pad does to the name.
#[derive(PartialEq, Debug)]
pub(super) enum Typed {
    Still,
    Done,
    Leave,
}
/// `at`: the row and the column of the chosen key.
pub(super) fn typed(at: &mut [usize; 2], name: &mut String, key: Key) -> Typed {
    let [row, column] = at;
    // (Enter is as high as two rows)
    let enter = *column == WIDE && *row > 1;
    let mut put = |c: char| {
        if name.len() < LONGEST {
            name.push(c);
        }
    };
    match key {
        Key::Up => *row = if enter { 1 } else { (*row + 3) % 4 },
        Key::Down => *row = if enter { 0 } else { (*row + 1) % 4 },
        Key::Left => *column = (*column + WIDE) % (WIDE + 1),
        Key::Right => *column = (*column + 1) % (WIDE + 1),
        Key::Start => return if name.trim().is_empty() { Typed::Still } else { Typed::Done },
        Key::Button(0) => put(' '),
        _ if backs(key) || confirms(key) && *column == WIDE && *row == 0 => {
            if name.pop().is_none() && backs(key) {
                return Typed::Leave;
            }
        }
        _ if confirms(key) && enter => return typed(at, name, Key::Start),
        _ if confirms(key) => put(if *column == WIDE { ' ' } else { char::from(ROWS[*row][*column]) }),
        _ => {}
    }
    Typed::Still
}

/// The lilac plate of the keys, its corners as they are and the rest stretched; larger and red where it is chosen.
fn plate(b: &mut Board<'_>, r: [f32; 4], chosen: bool, time: f32) -> Result<()> {
    let grow = if chosen { 4.9 } else { 0. };
    let [x, y, right, bottom] = [r[0] - grow, r[1] - grow, r[2] + grow, r[3] + grow];
    let corner = if chosen { 10.4 } else { 8. };
    let tint = if chosen { tone(0x80, 0x19, 0x19, 0x66) } else { tone(0x80, 0x80, 0x80, 0x66) };
    let cuts = |from: f32, to: f32| [(from, from + corner, 0., 8.), (from + corner, to - corner, 8., 24.), (to - corner, to, 24., 32.)];
    for (left, right, u, v) in cuts(x, right) {
        for (top, bottom, s, t) in cuts(y, bottom) {
            b.image(PICTURES, 4, [left, top, right, bottom], [u, s, v, t], tint)?;
        }
    }
    if chosen {
        let light = (32. - 32. * (time * 0.1).cos()) as u8;
        b.light(PICTURES, 10, [x, y, right, bottom], [4., 4., 44., 44.], tone(0x80, 0x80, 0x80, light))?;
    }
    Ok(())
}
/// Over Mode Select's clouds and under its bronze head.
pub(super) fn keyboard(b: &mut Board<'_>, name: &str, at: Option<[usize; 2]>, time: f32) -> Result<()> {
    b.text(MIDDLE, 0, [320., 23.], 1., C::WHITE, "NAME ENTRY");
    for (left, right, u, v) in [(19., 83., 0., 64.), (83., 212., 63., 65.), (212., 276., 64., 128.)] {
        b.image(PICTURES, 1, [left, 83., right, 130.], [u, 0., v, 46.], C::WHITE)?;
    }
    for i in 0..LONGEST {
        let x = 42. + 20. * i as f32;
        let color = match i.cmp(&name.len()) {
            std::cmp::Ordering::Less => C::from_rgb(0, 255, 0),
            std::cmp::Ordering::Equal => C::RED,
            std::cmp::Ordering::Greater => C::WHITE,
        };
        b.cell(MIDDLE, [x, 102.], 1., color, b'_');
        if let Some(&c) = name.as_bytes().get(i) {
            b.cell(MIDDLE, [x, 94.], 1., C::WHITE, c);
        }
        if i == name.len() && at.is_some() && time % 32. < 16. {
            b.light(PICTURES, 2, [x - 5., 89., x + 28., 122.], [0., 0., 32., 32.], C::WHITE)?;
        }
    }
    let [beyond, _] = b.beyond();
    b.image(PICTURES, 3, [-beyond, 148., 640. + beyond, 313.], [0., 0., 16., 164.], tone(0x80, 0x80, 0x80, 0x66))?;
    let wide = [[440., 158., 617., 191.], [440., 196., 617., 229.], [440., 234., 617., 303.]];
    let key = |row: usize, column: usize| {
        let (x, y) = (22. + 38. * column as f32, 158. + 38. * row as f32);
        if column == WIDE {
            wide[row.min(2)]
        } else {
            [x, y, x + 33., y + 33.]
        }
    };
    // (the chosen key lies over its neighbours; without one, Enter was pressed)
    let [row, column] = at.unwrap_or([2, WIDE]);
    for (r, c) in (0..4).flat_map(|r| (0..=WIDE).map(move |c| (r, c))) {
        if (c < WIDE || r < 3) && key(r, c) != key(row, column) {
            plate(b, key(r, c), false, time)?;
        }
    }
    plate(b, key(row, column), true, time)?;
    b.image(PICTURES, 9, [446., 263., 607., 296.], [0., 0., 156., 26.], tone(0x80, 0x80, 0x80, 0x66))?;
    let pale = tone(0x80, 0x80, 0x80, 0x66);
    for (r, letters) in ROWS.iter().enumerate() {
        for (c, &letter) in letters.iter().enumerate() {
            b.cell(TITLE, [25.5 + 38. * c as f32, 162.5 + 38. * r as f32], 0.5, pale, letter);
        }
    }
    for (text, y) in [("Back Space", 164.9), ("Space", 202.9), ("Enter", 243.9), ("START", 271.9)] {
        b.text(MIDDLE, 0, [527., y], 0.7, pale, text);
    }
    for (button, y) in [(1, 162.5), (0, 200.5), (3, 267.5)] {
        b.button(button, [453.5, y]);
    }
    foot(b, "Enter your name. (10 characters maximum)", &[(2, "Input"), (1, "Delete")]);
    Ok(())
}
/// The question about the name; `lost`: what is held already goes with it.
pub(super) fn sign(b: &mut Board<'_>, name: &str, lost: bool, answer: usize, time: f32) {
    let ask = format!("Register as [{name}]?");
    let warning = "The saved game will be erased.";
    let half = b.width(SMALL, 1., if lost { warning } else { &ask }).max(b.width(SMALL, 1., &ask)) * 0.5 + 15.;
    let top = if lost { 160. } else { 180. };
    b.window([320. - half, top, 320. + half, 264.]);
    b.text(SMALL, 0, [320., top + 15.], 1., C::WHITE, &ask);
    if lost {
        b.text(SMALL, 0, [320., top + 37.], 1., tone(0x80, 0x4c, 0x0c, 0x80), warning);
    }
    for (i, text) in ["Yes", "No"].into_iter().enumerate() {
        let x = 282. + 75. * i as f32;
        let mut color = C::WHITE;
        if i == answer {
            let green = flat(0, 0x80, 0x40, 0x80);
            b.fade([x - 21., 231., x, 254.], true, green);
            b.fade([x + 21., 231., x, 254.], true, green);
            color = tone(0x80, 0x80, (64. - 64. * (time * 0.1).cos()) as u8, 0x80);
        }
        b.text(SMALL, 0, [x, 234.], 1., color, text);
    }
}
pub(super) fn tutorial(b: &mut Board<'_>, c: &Campaign, page: usize) -> Result<()> {
    b.image(TUTORIAL, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    heading(b, "Tutorial");
    let pages = &c.book.tutorial;
    b.lines([21., 79.], 20., C::WHITE, &pages[page].replace("#S", "the START Button"));
    b.text(SMALL, 1, [616., 359.], 1., C::WHITE, &format!("({}/{} Page)", page + 1, pages.len()));
    let next = if page + 1 < pages.len() { "Next Page" } else { "End Tutorial" };
    foot(b, "", &[(2, next), (1, "Previous Page")][..1 + usize::from(page > 0)]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_name_is_typed_and_taken_back() {
        let (mut at, mut name) = ([0; 2], String::new());
        let mut press = |keys: &[Key]| {
            let last = keys.iter().map(|&k| typed(&mut at, &mut name, k)).last().unwrap();
            (last, name.clone())
        };
        assert_eq!(press(&[Key::Start]), (Typed::Still, String::new()));
        assert_eq!(press(&[Key::Right, Key::Button(2), Key::Right, Key::Button(2)]).1, "BC");
        // to Enter, up from it to Space, and from Back Space to Back Space
        assert_eq!(press(&[Key::Left, Key::Left, Key::Left, Key::Down, Key::Down, Key::Button(2)]).0, Typed::Done);
        assert_eq!(press(&[Key::Up, Key::Button(2)]).1, "BC ");
        assert_eq!(press(&[Key::Up, Key::Button(2), Key::Button(3)]).1, "B");
        assert_eq!(press(&[Key::Button(3), Key::Button(3)]).0, Typed::Leave);
        assert_eq!(press(&[Key::Button(0)].repeat(12)).1.len(), LONGEST);
        assert_eq!(press(&[Key::Start]).0, Typed::Still);
    }
}
