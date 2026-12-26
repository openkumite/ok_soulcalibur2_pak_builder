//! The windows START opens in a fight: each mode's menu, Practice's options and the command list (`docs/soulcalibur2.md`).
use super::{
    board::{tone, Board, MIDDLE, SMALL},
    menu::{self, backs, confirms, foot, moved, shine, LEVELS},
    practice::{Setup, DRILLS},
    rules::{
        practice::{Guide, Technique},
        Fight,
    },
    Mode, Play, Screen,
};
use kumite_sdk::{ui::Color32 as C, Key};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Menu,
    Options,
    Drills,
    Ways(usize),
    Book,
    /// What the mission is about; the row is the first line seen.
    Mission,
    Leave,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Go {
    Close,
    Reset,
    Options,
    Book,
    Mission,
    GiveUp,
    Select,
    Leave,
}
type Item = (&'static str, &'static str, Go);
const CLOSE: Item = ("CLOSE", "Close this menu.", Go::Close);
const BOOK: Item = ("COMMAND LIST", "Open the Command List.", Go::Book);
const SELECT: Item = ("CHARACTER SELECT", "Return to the Character Select Screen.", Go::Select);
const EXIT: Item = ("EXIT", "Return to the Title Screen.", Go::Leave);
fn items(mode: Mode) -> &'static [Item] {
    match mode {
        Mode::Practice => &[CLOSE, ("RESET POSITIONS", "Return to the initial positions.", Go::Reset), ("PRACTICE OPTIONS", "Open the Practice Options Menu.", Go::Options), BOOK, SELECT, EXIT],
        Mode::Watch => &[CLOSE, SELECT, EXIT],
        Mode::WeaponMaster => &[CLOSE, BOOK, ("MISSION", "Read the explanation of the mission.", Go::Mission), ("GIVE UP", "Cancel the mission and return to\nthe map.", Go::GiveUp), EXIT],
        _ => &[CLOSE, BOOK, EXIT],
    }
}
const OPTIONS: [(&str, &str); 7] = [
    ("CLOSE", "Close this menu."),
    ("TRAINING TYPE", "Select practice settings."),
    ("FREE STYLE SETTINGS", "Set the opponent's movements."),
    ("CPU LEVEL", "Set opponent's difficulty."),
    ("COUNTER", "Select Counter."),
    ("INFORMATION TYPE", "Set data display type."),
    ("DEFAULT PRACTICE SETTING", "Revert all practice options to default."),
];
const INFO: [(&str, &str); 3] = [("NONE", "NONE: No information displayed."), ("SIMPLE", "SIMPLE: Display limited information."), ("FULL", "FULL: Display all information.")];
/// The value of an option and its help.
fn value(s: &Setup, row: usize) -> Option<(&'static str, &'static str)> {
    Some(match row {
        1 if s.cpu => ("VS CPU", "VS CPU: Practice against an opponent under\nmatch-like settings."),
        1 => ("FREE STYLE", "FREE STYLE: Practice against an opponent with\nset movements."),
        3 => LEVELS[s.level],
        4 if s.counter => ("ATTACK", "ATTACK: 1st hit will be a Counter."),
        4 => ("NONE", "NONE: No forced Counter will be set."),
        5 => INFO[s.info],
        _ => return None,
    })
}
fn turn(s: &mut Setup, row: usize, on: bool) {
    let step = |v: &mut usize, n: usize| *v = if on { (*v + 1).min(n - 1) } else { v.saturating_sub(1) };
    match row {
        1 => s.cpu = on,
        3 => step(&mut s.level, LEVELS.len()),
        4 => s.counter = on,
        5 => step(&mut s.info, INFO.len()),
        _ => {}
    }
}
/// Options that do nothing with the kind of training chosen.
fn off(s: &Setup, row: usize) -> bool {
    row == if s.cpu { 2 } else { 3 }
}

/// The command list's place: its category (the last is the help), the move and the first one seen.
#[derive(Clone, Copy, Default)]
struct Book {
    tab: usize,
    row: usize,
    top: usize,
}
const HELP: usize = 8;
const MOVES: usize = 4;
const LINES: usize = 9;
impl Book {
    fn at(tab: usize) -> Self {
        Self { tab, ..Self::default() }
    }
    fn first(guide: &Guide) -> Self {
        Self::at(guide.iter().position(|moves| !moves.is_empty()).unwrap_or(HELP))
    }
    fn key(&mut self, key: Key, guide: &Guide) {
        match key {
            Key::Left | Key::Right => {
                let step = if key == Key::Left { HELP } else { 1 };
                let mut tab = (self.tab + step) % (HELP + 1);
                while guide.get(tab).is_some_and(Vec::is_empty) {
                    tab = (tab + step) % (HELP + 1);
                }
                *self = Self::at(tab);
            }
            Key::Up | Key::Down if self.tab == HELP => {
                self.top = if key == Key::Up { self.top.saturating_sub(1) } else { (self.top + 1).min(EXPLAINED.len() - LINES) };
            }
            Key::Up | Key::Down => {
                self.row = moved(self.row, guide[self.tab].len().max(1), key);
                self.top = self.top.clamp((self.row + 1).saturating_sub(MOVES), self.row);
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
pub(super) struct Pause {
    side: usize,
    /// The windows open over each other and the choice in each.
    open: Vec<(Page, usize)>,
    book: Book,
    /// The fight stands still behind it.
    pub still: bool,
}
impl Pause {
    pub fn new(side: usize) -> Self {
        Self { side, open: vec![(Page::Menu, 0)], book: Book::default(), still: true }
    }
    /// Only the question whether to leave, the fight against the clock going on behind it.
    pub fn leaving(side: usize) -> Self {
        Self { open: vec![(Page::Leave, 1)], still: false, ..Self::new(side) }
    }
}

impl Play {
    pub(super) fn paused(&self) -> bool {
        self.pause.as_ref().is_some_and(|p| p.still)
    }
    pub(super) fn open_pause(&mut self, side: usize) {
        self.since = self.tick;
        self.pause = Some(if self.mode.timed() { Pause::leaving(side) } else { Pause::new(side) });
    }
    pub(super) fn pause_key(&mut self, key: Key) {
        self.since = self.tick;
        let mode = self.mode;
        let (Some(pause), Some(fight)) = (&mut self.pause, &mut self.fight) else { return };
        if key == Key::Start {
            self.pause = None;
            return;
        }
        let Some(&(page, row)) = pause.open.last() else { return };
        let setup = &mut self.training.setup;
        let count = match page {
            Page::Menu => items(mode).len(),
            Page::Options => OPTIONS.len(),
            Page::Drills => DRILLS.len() + 1,
            Page::Ways(drill) => DRILLS[drill].ways.len() + 1,
            Page::Book => 1,
            Page::Mission => super::atlas::told(&self.campaign),
            Page::Leave => 2,
        };
        if backs(key) || confirms(key) && row == 0 && !matches!(page, Page::Book | Page::Leave) || confirms(key) && page == Page::Mission {
            pause.open.pop();
            if pause.open.is_empty() {
                self.pause = None;
            }
            return;
        }
        if let Some(open) = pause.open.last_mut() {
            open.1 = if page == Page::Mission && (key == Key::Up && row == 0 || key == Key::Down && row + 1 == count) { row } else { moved(row, count, key) };
            while page == Page::Options && off(setup, open.1) {
                open.1 = moved(open.1, count, key);
            }
        }
        let style = fight.actors[pause.side.min(1)].style.clone();
        let guide = &style.guide;
        if page == Page::Book {
            pause.book.key(key, guide);
        }
        if page == Page::Options && matches!(key, Key::Left | Key::Right) {
            turn(setup, row, key == Key::Right);
            fight.cpu_profile(super::PROFILES[setup.level]);
        }
        if !confirms(key) {
            return;
        }
        match page {
            Page::Menu => match items(mode)[row].2 {
                Go::Close => {}
                Go::Reset => {
                    self.training.reset(fight);
                    self.pause = None;
                }
                Go::Options => pause.open.push((Page::Options, 0)),
                Go::Book => {
                    if guide.get(pause.book.tab).is_some_and(Vec::is_empty) {
                        pause.book = Book::first(guide);
                    }
                    pause.open.push((Page::Book, 0));
                }
                Go::Mission => pause.open.push((Page::Mission, 0)),
                Go::GiveUp => {
                    self.pause = None;
                    self.mission_result(false, 0, 0);
                }
                Go::Select => self.leave(),
                Go::Leave => pause.open.push((Page::Leave, 1)),
            },
            Page::Options if row == 2 => pause.open.push((Page::Drills, 0)),
            Page::Options if row == 6 => {
                *setup = Setup::default();
                fight.cpu_profile(super::PROFILES[setup.level]);
            }
            Page::Drills => pause.open.push((Page::Ways(row - 1), 0)),
            Page::Ways(drill) => {
                setup.drill = (drill, row - 1);
                pause.open.pop();
            }
            Page::Book if mode == Mode::Practice && pause.side == 0 => {
                let at = (pause.book.tab, pause.book.row);
                if guide.get(at.0).and_then(|moves| moves.get(at.1)).is_some_and(|m| !m.inputs.is_empty())
                    && let Some(list) = self.pause.take()
                {
                    self.training.show(list, at, fight);
                }
            }
            Page::Leave if row == 0 => {
                self.leave();
                self.screen = Screen::Title;
            }
            Page::Leave => {
                pause.open.pop();
                if pause.open.is_empty() {
                    self.pause = None;
                }
            }
            _ => {}
        }
    }
}

const BLUE: [u8; 3] = [22, 33, 80];
const EDGE: [u8; 3] = [0x80, 0x80, 0xa0];
fn solid([r, g, b]: [u8; 3]) -> C {
    C::from_rgb(r, g, b)
}

/// The windows' letters: the middle face at four fifths.
const LINE: f32 = 0.8;
const STEP: f32 = 19.;
struct Window {
    at: [f32; 4],
    top: f32,
}
/// A window with its heading and the light on the chosen line.
fn window(b: &mut Board<'_>, at: [f32; 4], across: i8, heading: &str, row: usize, time: f32) -> Window {
    b.window(at);
    let [x, y, right, _] = at;
    b.text(MIDDLE, across, [if across == 0 { (x + right) * 0.5 } else { x + 6. }, y + 7.], LINE, tone(0x78, 0x30, 0x18, 0x80), heading);
    b.fill([x + 5., y + 25., right - 7., y + 26.], C::WHITE);
    let top = y + 27.;
    let line = top + STEP * row as f32;
    shine(b, [x + 4., line, right - 7., line + 18.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
    Window { at, top }
}
fn ink(here: bool, dim: bool, time: f32) -> C {
    if here {
        tone(0x80, 0x80, (64. - 64. * (time * 0.1).cos()) as u8, 0x80)
    } else if dim {
        tone(0x40, 0x40, 0x40, 0x80)
    } else {
        tone(0x7c, 0x7c, 0x7c, 0x80)
    }
}
impl Window {
    fn line(&self, b: &Board<'_>, across: i8, i: usize, color: C, text: &str) {
        let [x, _, right, _] = self.at;
        let x = if across == 0 { (x + right) * 0.5 } else { x + 6. };
        b.text(MIDDLE, across, [x, self.top + STEP * i as f32], LINE, color, text);
    }
}
fn tall(rows: usize) -> f32 {
    33. + STEP * rows as f32
}
/// A question, YES the first answer.
pub(super) fn ask(b: &mut Board<'_>, question: &str, row: usize, time: f32) {
    b.window([201., 130., 440., 231.]);
    b.lines([237., 139.], 18., C::WHITE, question);
    b.fill([206., 181., 433., 182.], C::WHITE);
    let line = 183. + STEP * row as f32;
    shine(b, [205., line, 433., line + 18.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
    for (i, text) in ["YES", "NO"].into_iter().enumerate() {
        b.text(MIDDLE, 0, [320., 183. + STEP * i as f32], LINE, ink(i == row, false, time), text);
    }
}
/// What the choice does, over a black band.
pub(super) fn tell(b: &mut Board<'_>, help: &str) {
    foot(b, if help.contains('\n') { 378. } else { 392. });
    b.foot(help, true);
}
fn tell_value(b: &mut Board<'_>, what: &str, value: &str) {
    let top = if value.contains('\n') { 359. } else { 381. };
    foot(b, top - 4.);
    b.lines([20., top], 16., C::WHITE, what);
    b.lines([20., top + 21.5], 18., C::WHITE, value);
}

pub(super) fn paint(b: &mut Board<'_>, game: &Play, fight: &Fight, pause: &Pause) {
    let (mode, tick, setup) = (game.mode, game.tick, &game.training.setup);
    let (title, guide) = (&menu::title(mode, game.variant), &fight.actors[pause.side.min(1)].style.guide);
    let time = game.tick.wrapping_sub(game.since) as f32;
    if pause.still && super::hud::blinks(tick) {
        b.spaced(SMALL, -1, [83., 6.], if pause.side == 0 { "1P PAUSE" } else { "2P PAUSE" });
    }
    let Some(&(page, row)) = pause.open.last() else { return };
    match page {
        Page::Menu => {
            let items = items(mode);
            let wide = items.iter().map(|i| b.width(MIDDLE, LINE, i.0)).fold(b.width(MIDDLE, LINE, title), f32::max) * 0.5 + 4.;
            let y = if mode == Mode::Practice { 45. } else { 90. };
            let w = window(b, [320. - wide, y, 320. + wide, y + tall(items.len())], 0, title, row, time);
            for (i, item) in items.iter().enumerate() {
                w.line(b, 0, i, ink(i == row, false, time), item.0);
            }
            tell(b, items[row].1);
        }
        Page::Options => {
            let w = window(b, [99., 96., 543., 262.], -1, "PRACTICE OPTIONS", row, time);
            let usual = Setup::default();
            for (i, (name, _)) in OPTIONS.iter().enumerate() {
                w.line(b, -1, i, ink(i == row, off(setup, i), time), name);
                let Some((text, _)) = value(setup, i) else { continue };
                let same = value(&usual, i).is_some_and(|v| v.0 == text);
                let color = match (off(setup, i), same) {
                    (true, _) => tone(0x38, 0x48, 0x38, 0x80),
                    (_, true) => tone(0, 0x7c, 0, 0x80),
                    _ => C::WHITE,
                };
                let y = w.top + STEP * i as f32;
                b.text(MIDDLE, 1, [514., y], LINE, color, text);
                if i == row {
                    let left = 514. - b.width(MIDDLE, LINE, text) - 9.;
                    for (on, x, arrow) in [(false, left, "\u{3}"), (true, 524., "\u{1}")] {
                        let mut next = *setup;
                        turn(&mut next, i, on);
                        b.text(MIDDLE, 0, [x, y], LINE, if next == *setup { tone(0x30, 0x30, 0x30, 0x80) } else { C::WHITE }, arrow);
                    }
                }
            }
            match value(setup, row) {
                Some((_, help)) => tell_value(b, OPTIONS[row].1, help),
                None => tell(b, OPTIONS[row].1),
            }
        }
        Page::Drills | Page::Ways(_) => {
            let (drill, way) = if let Page::Ways(drill) = page { (drill + 1, Some(row)) } else { (row, None) };
            let w = window(b, [203., 77., 438., 281.], -1, "FREE STYLE SETTINGS", drill, time);
            w.line(b, -1, 0, ink(drill == 0, false, time), "CLOSE");
            for (i, d) in DRILLS.iter().enumerate() {
                w.line(b, -1, i + 1, ink(drill == i + 1, false, time), d.name);
            }
            let Some(way) = way else {
                return tell(b, drill.checked_sub(1).map_or(CLOSE.1, |i| DRILLS[i].help));
            };
            let d = &DRILLS[drill - 1];
            let wide = d.ways.iter().map(|i| b.width(MIDDLE, LINE, i.0)).fold(b.width(MIDDLE, LINE, d.name), f32::max) + 14.;
            let w = window(b, [362., 160., 362. + wide, 160. + tall(d.ways.len() + 1)], -1, d.name, way, time);
            w.line(b, -1, 0, ink(way == 0, false, time), "CLOSE");
            for (i, (name, _)) in d.ways.iter().enumerate() {
                let color = if way != i + 1 && setup.drill == (drill - 1, i) { tone(0, 0x7c, 0, 0x80) } else { ink(way == i + 1, false, time) };
                w.line(b, -1, i + 1, color, name);
            }
            tell(b, way.checked_sub(1).map_or(CLOSE.1, |i| d.ways[i].1));
        }
        Page::Mission => {
            super::atlas::mission(b, &game.campaign, row, false).unwrap_or_else(|e| kumite_sdk::log(&format!("mission: {e:#}")));
            tell(b, CLOSE.1);
        }
        Page::Leave => {
            ask(b, "Return to the Title\nScreen?", row, time);
            tell(b, if row == 0 { EXIT.1 } else { CLOSE.1 });
        }
        Page::Book => list(b, guide, pause.book, mode == Mode::Practice && pause.side == 0, time, tick),
    }
}

/// Left ends of the categories' cells.
const TABS: [(f32, &str); HELP + 1] = [(101., "A"), (145., "B"), (189., "K"), (233., "Th"), (277., "Misc"), (367., "Sign"), (411., "Qk"), (455., "Pow"), (499., "HELP")];
fn tab(b: &Board<'_>, [x, y]: [f32; 2], text: &str) {
    if text.len() == 1 {
        b.text(MIDDLE, 0, [x, y], 1., C::WHITE, text);
    } else {
        b.text(SMALL, 0, [x, y + 2.], 1., C::WHITE, text);
    }
}
/// A panel of the list: blue, lighter in the middle.
fn panel(b: &mut Board<'_>, r: [f32; 4]) {
    b.fill(r, solid(BLUE));
    bloom(b, r, C::from_rgba_unmultiplied(50, 68, 150, 110));
}
fn bloom(b: &mut Board<'_>, [x, y, right, bottom]: [f32; 4], glow: C) {
    let half = (x + right) * 0.5;
    for i in 0..16 {
        let d = (bottom - y) * 0.5 * i as f32 / 16.;
        let color = glow.gamma_multiply(1. / 16.);
        b.fade([x, y + d, half, bottom - d], true, color);
        b.fade([right, y + d, half, bottom - d], true, color);
    }
}
fn frame(b: &mut Board<'_>) {
    b.fill([68., 24., 573., 432.], solid(EDGE));
    b.fill([70., 26., 571., 430.], C::BLACK);
    b.fill([76., 380., 560., 405.], solid(BLUE));
}
fn list(b: &mut Board<'_>, guide: &Guide, book: Book, shows: bool, time: f32, tick: usize) {
    frame(b);
    panel(b, [76., 380., 560., 405.]);
    for (i, (x, text)) in TABS.into_iter().enumerate() {
        let r = [x, 28., x + 40., 52.];
        b.fill(r, solid(BLUE));
        if i == book.tab {
            green(b, r, time);
        }
        tab(b, [x + 20., 29.], text);
    }
    let x = TABS[book.tab].0;
    let pulse = (80. + 48. * (time * 0.1).cos()) as u8;
    for (x, arrow) in [(x - 8., "\u{3}"), (x + 48., "\u{1}")] {
        b.text(MIDDLE, 0, [x, 30.], 1., tone(0, pulse, pulse, 0x80), arrow);
    }
    let (count, seen) = guide.get(book.tab).map_or((EXPLAINED.len(), LINES), |moves| (moves.len(), MOVES));
    b.fill([76., 54., 570., 366.], solid(BLUE));
    b.fill([561., 56., 569., 365.], C::from_rgb(8, 12, 32));
    let part = |n: usize| 56. + 309. * (n as f32 / count.max(1) as f32).min(1.);
    b.fill([561., part(book.top), 569., part(book.top + seen)], solid(EDGE));
    if let Some(moves) = guide.get(book.tab) {
        for i in 0..MOVES {
            let y = 57. + 78. * i as f32;
            panel(b, [80., y + 22., 508., y + 74.]);
            b.fill([80., y, 556., y + 22.], C::BLACK);
            b.fill([508., y, 556., y + 74.], C::BLACK);
            b.fill([76., y + 75., 560., y + 76.], solid(EDGE));
            let Some(entry) = moves.get(book.top + i) else { continue };
            if book.top + i == book.row {
                green(b, [76., y - 3., 560., y + 74.], time);
            }
            technique(b, y, book.top + i, entry);
        }
    } else {
        b.fill([76., 54., 560., 366.], C::BLACK);
        bloom(b, [76., 54., 560., 366.], C::from_rgb(28, 40, 98));
        for (i, line) in EXPLAINED.iter().skip(book.top).take(LINES).enumerate() {
            line.paint(b, 73. + 32. * i as f32, tick);
        }
    }
    b.fill([76., 366., 560., 380.], C::BLACK);
    b.fill([76., 366., 560., 367.], solid(EDGE));
    if shows && book.tab != HELP {
        b.button(2, [341.5, 402.5]);
        b.text(SMALL, -1, [360., 404.], 1., C::WHITE, "Show move");
    }
    b.button(1, [464.5, 402.5]);
    b.text(SMALL, -1, [483., 404.], 1., C::WHITE, "Back");
}
/// The green light on the chosen move, going to and fro.
fn green(b: &mut Board<'_>, [x, y, right, bottom]: [f32; 4], time: f32) {
    let peak = x + (right - x) * (0.5 + 0.5 * (time * 0.0407).sin());
    let color = C::from_rgb(0x19, 0xa5, 0x19);
    b.glow([x, y, peak, bottom], color);
    b.glow([right, y, peak, bottom], color);
}
/// A move's number, name, heights, badge and buttons, from the top of its bar.
fn technique(b: &Board<'_>, y: f32, index: usize, entry: &Technique) {
    b.text(SMALL, 1, [106., y + 2.], 1., C::WHITE, &(index + 1).to_string());
    b.text(SMALL, 0, [114., y + 2.], 1., C::WHITE, ":");
    b.text(SMALL, -1, [123., y + 2.], 1., C::WHITE, &entry.name);
    // (a special mid is as wide as two)
    let mut x = 501.;
    for mark in entry.heights.iter().rev().filter_map(|&h| Mark::of_height(h)) {
        x -= mark.wide();
        mark.paint(b, [x, y - 1.]);
    }
    if let Some(mark) = entry.badge.and_then(Mark::of_badge) {
        mark.paint(b, [512., y - 1.]);
    }
    buttons(b, [85., y + 49.], &entry.command);
}
/// The bar over the picture while a move is shown.
pub(super) fn shown(b: &mut Board<'_>, guide: &Guide, (tab, row): (usize, usize), data: bool) {
    if let Some(entry) = guide.get(tab).and_then(|moves| moves.get(row)).filter(|_| data) {
        let [r, g, bl] = BLUE;
        b.fill([23., 24., 504., 99.], C::from_rgba_unmultiplied(r, g, bl, 170));
        b.fill([26., 25., 453., 46.], C::from_black_alpha(200));
        b.fill([453., 25., 501., 97.], C::from_black_alpha(200));
        // (as in the list, 54 units further left)
        b.shifted(-54., |b| technique(b, 25., row, entry));
    }
    let y = 381.;
    b.button(0, [400., y - 1.5]);
    b.text(SMALL, -1, [420., y], 1., C::WHITE, if data { "Turn data OFF" } else { "Turn data ON" });
    b.button(1, [552.5, y - 1.5]);
    b.text(SMALL, -1, [571., y], 1., C::WHITE, "Back");
}

/// A letter in a circle or a pill of the letter sheet: its cell there, its colour, and whether it is a pill.
#[derive(Clone, Copy)]
struct Mark([u8; 2], [u8; 3], bool);
impl Mark {
    const HIGH: Self = Self([11, 0], [0x5f, 0x19, 0x80], false);
    const MID: Self = Self([0, 1], [0x7c, 0x7a, 0], false);
    const LOW: Self = Self([1, 1], [0x39, 0x4f, 0x80], false);
    const SPECIAL_MID: Self = Self([2, 1], [0, 0x58, 0x1c], true);
    const STANCE: Self = Self([3, 1], [0, 0x80, 0x80], true);
    const UNBLOCKABLE: Self = Self([4, 1], [0x73, 0x1e, 0x1e], false);
    const MOVEMENT: Self = Self([5, 1], [0x55, 0x4b, 0x77], true);
    const THROW: Self = Self([6, 1], [0x80, 0x3a, 0x39], false);
    const ATTACK_THROW: Self = Self([7, 1], [0x73, 0x32, 0x0d], true);
    const GUARD_BREAK: Self = Self([8, 1], [0x7a, 0x50, 0x5e], true);
    const GUARD_IMPACT: Self = Self([9, 1], [0x2c, 0x67, 0x2c], true);

    fn of_height(height: u8) -> Option<Self> {
        Some(match height {
            b'U' => Self::HIGH,
            b'M' => Self::MID,
            b'L' => Self::LOW,
            b'S' => Self::SPECIAL_MID,
            b'T' => Self::THROW,
            _ => return None,
        })
    }
    fn of_badge(badge: u8) -> Option<Self> {
        Some(match badge {
            b'P' => Self::MOVEMENT,
            b'K' => Self::STANCE,
            b'B' => Self::UNBLOCKABLE,
            b'G' => Self::GUARD_BREAK,
            b'I' => Self::GUARD_IMPACT,
            b'D' => Self::ATTACK_THROW,
            _ => return None,
        })
    }
    fn wide(self) -> f32 {
        if self.2 {
            37.
        } else {
            19.
        }
    }
    fn paint(self, b: &Board<'_>, at: [f32; 2]) {
        let Self([column, row], [r, g, bl], _) = self;
        b.mark([2. + 40. * f32::from(column), 540. + 22. * f32::from(row)], at, tone(r, g, bl, 0x80));
    }
}

/// The symbols of a command in the middle face: pressed buttons and directions, held ones (`-` behind them), and
/// buttons slid over (small letters), which are drawn small.
fn symbols(command: &str) -> Vec<(u8, bool)> {
    let c = command.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let held = c.get(i + 1) == Some(&b'-');
        let symbol = match c[i].to_ascii_uppercase() {
            b'A' => Some([0x06, 0x86]),
            b'B' => Some([0x07, 0x87]),
            b'K' => Some([0x08, 0x88]),
            b'G' => Some([0x05, 0x85]),
            b'N' => Some([0x19, 0x19]),
            n @ b'1'..=b'9' => Some([0x0a + n - b'0', 0x14 + n - b'0']),
            _ => None,
        };
        out.push((symbol.map_or(c[i], |s| s[usize::from(held)]), c[i].is_ascii_lowercase()));
        i += if symbol.is_some() && held { 2 } else { 1 };
    }
    out
}
/// A command as the disc writes it; `at`: its last line.
fn buttons(b: &Board<'_>, [left, y]: [f32; 2], command: &str) {
    let lines: Vec<_> = command.split(';').collect();
    for (i, line) in lines.iter().enumerate() {
        let y = y - 22. * (lines.len() - 1 - i) as f32;
        let mut x = left;
        let mut rest = line.trim_end();
        if let Some((n, after)) = rest.strip_prefix("$r").and_then(|r| r.split_at_checked(3)) {
            x += n.parse::<f32>().unwrap_or_default();
            rest = after;
        }
        while !rest.is_empty() {
            let (words, inside) = rest.split_once('[').unwrap_or((rest, ""));
            b.text(SMALL, -1, [x, y + 1.], 1., C::WHITE, words);
            x += b.width(SMALL, 1., words);
            let (keys, after) = inside.split_once(']').unwrap_or((inside, ""));
            x += b.cells([x, y], &symbols(keys), keys);
            rest = after;
        }
    }
}

/// The help of the command list.
enum Line {
    Gap,
    Head(&'static str),
    Term(&'static str),
    Words(&'static str),
    /// A command's symbol; the directions take turns, `-` held.
    Key(&'static str, &'static str),
    Ways(&'static str, &'static str),
    Mark(Mark, &'static str),
    Tab(&'static str, &'static str),
}
impl Line {
    fn paint(&self, b: &Board<'_>, y: f32, tick: usize) {
        let words = |x: f32, text: &str| b.lines([x, y], 18., C::WHITE, text);
        match *self {
            Self::Gap => {}
            Self::Head(text) => words(96., text),
            Self::Term(text) => words(126., text),
            Self::Words(text) => b.lines([157., if text.contains('\n') { y - 9. } else { y }], 18., C::WHITE, text),
            Self::Key(key, text) => {
                b.cells([163., y], &symbols(key), key);
                words(222., text);
            }
            Self::Ways(held, text) => {
                let way = format!("{}{held}", [6, 9, 8, 7, 4, 1, 2, 3][tick / 30 % 8]);
                b.cells([163., y], &symbols(&way), &way);
                words(222., text);
            }
            Self::Mark(mark, text) => {
                mark.paint(b, [163., y]);
                words(222., text);
            }
            Self::Tab(name, text) => {
                b.fill([161., y + 1., 201., y + 25.], solid(BLUE));
                tab(b, [181., y + 2.], name);
                words(222., text);
            }
        }
    }
}
const EXPLAINED: [Line; 52] = [
    Line::Head("< Button Explanation >"),
    Line::Key("A", "Horizontal Attack Button"),
    Line::Key("A-", "Hold Horizontal Attack Button"),
    Line::Key("B", "Vertical Attack Button"),
    Line::Key("B-", "Hold Vertical Attack Button"),
    Line::Key("K", "Kick Button"),
    Line::Key("K-", "Hold Kick Button"),
    Line::Key("G", "Guard Button"),
    Line::Key("G-", "Hold Guard Button"),
    Line::Ways("", "Directional Button"),
    Line::Ways("-", "Hold Directional Button"),
    Line::Key("aA", "Slide Input"),
    Line::Key("N", "Neutral"),
    Line::Gap,
    Line::Head("< Legend >"),
    Line::Mark(Mark::HIGH, "High Attack"),
    Line::Mark(Mark::MID, "Mid Attack"),
    Line::Mark(Mark::SPECIAL_MID, "Special Mid Attack"),
    Line::Mark(Mark::LOW, "Low Attack"),
    Line::Mark(Mark::THROW, "Throw"),
    Line::Mark(Mark::UNBLOCKABLE, "Unblockable Attack"),
    Line::Mark(Mark::ATTACK_THROW, "Attack Throw"),
    Line::Mark(Mark::MOVEMENT, "Special Movement"),
    Line::Mark(Mark::GUARD_BREAK, "Guard Break properties"),
    Line::Mark(Mark::GUARD_IMPACT, "Guard Impact properties"),
    Line::Mark(Mark::STANCE, "Switch to stance"),
    Line::Gap,
    Line::Head("< Category Explanation >"),
    Line::Tab("A", "Horizontal Attacks"),
    Line::Tab("B", "Vertical Attacks"),
    Line::Tab("K", "Kick Attacks"),
    Line::Tab("Th", "Throws"),
    Line::Tab("Misc", "Miscellaneous Moves"),
    Line::Tab("Sign", "Signature Moves"),
    Line::Tab("Qk", "Quick Attacks"),
    Line::Tab("Pow", "Powerful Attacks"),
    Line::Gap,
    Line::Head("< Terminology Explanation >"),
    Line::Term("[Hold Input]"),
    Line::Words("Hold down button longer"),
    Line::Term("[Delayed Input]"),
    Line::Words("Input buttons a bit slower"),
    Line::Term("[Slide Input]"),
    Line::Words("Input buttons rapidly"),
    Line::Term("[Neutral]"),
    Line::Words("Release Directional Button"),
    Line::Term("[Special Mid]"),
    Line::Words("Possible to block with Standing and\nCrouching Guard"),
    Line::Term("[Attack Throw]"),
    Line::Words("Turns into a throw if attack lands"),
    Line::Term("[Guard Break]"),
    Line::Words("Crushes opponent's guard"),
];
/// Practice's own part of the picture: what the opponent does and what the hits came to.
pub(super) fn practice(b: &mut Board<'_>, setup: &Setup, hit: (i32, u8), combo: Option<i32>, last: Option<i32>) {
    let cyan = tone(0x28, 0x80, 0x80, 0x80);
    let yellow = tone(0x80, 0x80, 0, 0x80);
    let beyond = b.beyond()[0].clamp(0., 128.);
    b.spaced(SMALL, -1, [443. + beyond, 6.], "PRACTICE");
    b.text(SMALL, -1, [345. + beyond, 29.], 1., tone(0x80, 0x4c, 0x0c, 0x80), if setup.cpu { "VS CPU" } else { "FREE STYLE" });
    if setup.cpu {
        b.text(SMALL, -1, [345. + beyond, 49.], 1., C::WHITE, LEVELS[setup.level].0);
    } else {
        let d = &DRILLS[setup.drill.0];
        b.text(SMALL, -1, [345. + beyond, 49.], 1., C::WHITE, &format!("{} {}", d.name, d.ways[setup.drill.1].0));
    }
    let [x, y, right, bottom] = [41. - beyond, 25., 260. - beyond, 87.5];
    b.fill([x, y, right, bottom], C::from_black_alpha(120));
    for r in [[x, y, right, y + 1.5], [x, bottom - 1.5, right, bottom], [x, y, x + 2., bottom], [right - 2., y, right, bottom]] {
        b.fill(r, C::from_gray(230));
    }
    let left = |x: f32, y: f32, color: C, text: &str| b.text(SMALL, -1, [x - beyond, y], 1., color, text);
    left(46., 29., yellow, "ATTACK DATA");
    left(47., 49., cyan, "DAMAGE :");
    left(47., 65., cyan, "TOTAL :");
    let number = |x: f32, y: f32, color: C, n: i32| b.text(SMALL, 1, [x - beyond, y], 1., color, &n.to_string());
    number(150., 49., C::WHITE, hit.0);
    left(160., 49., C::WHITE, &format!("({}%)", hit.1));
    number(150., 65., C::WHITE, combo.unwrap_or(0));
    if let Some(last) = last {
        number(192., 65., yellow, last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_become_the_sheets_symbols() {
        let whole = |command| symbols(command).iter().map(|s| s.0).collect::<Vec<_>>();
        assert_eq!(whole("A A 2(8)"), [6, b' ', 6, b' ', 0x0c, b'(', 0x12, b')']);
        assert_eq!(whole("3-(9-)B+K-"), [0x17, b'(', 0x1d, b')', 7, b'+', 0x88]);
        assert_eq!(symbols("agA"), [(6, true), (5, true), (6, false)]);
    }
    #[test]
    fn the_list_skips_empty_categories_and_follows_the_choice() {
        let mut guide = Guide::default();
        let entry = || Technique::default();
        guide[1] = (0..6).map(|_| entry()).collect();
        guide[4] = vec![entry()];
        let mut book = Book::first(&guide);
        assert_eq!(book.tab, 1);
        for _ in 0..4 {
            book.key(Key::Down, &guide);
        }
        assert_eq!((book.row, book.top), (4, 1));
        book.key(Key::Down, &guide);
        book.key(Key::Down, &guide);
        assert_eq!((book.row, book.top), (0, 0));
        book.key(Key::Right, &guide);
        assert_eq!(book.tab, 4);
        book.key(Key::Right, &guide);
        assert_eq!(book.tab, HELP);
        for _ in 0..60 {
            book.key(Key::Down, &guide);
        }
        assert_eq!(book.top, EXPLAINED.len() - LINES);
        book.key(Key::Right, &guide);
        assert_eq!((book.tab, book.top), (1, 0));
    }
    #[test]
    fn options_stop_at_their_ends() {
        let mut s = Setup::default();
        for row in 0..OPTIONS.len() {
            for on in [true, false] {
                for _ in 0..9 {
                    turn(&mut s, row, on);
                    assert_eq!(value(&s, row).is_some(), matches!(row, 1 | 3 | 4 | 5));
                }
            }
        }
        assert!(off(&s, 3) && !off(&s, 2));
    }
}
