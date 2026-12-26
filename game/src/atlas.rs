//! Weapon Master's screens, as the original draws them on its board of 640 x 448.
use super::board::{flat, tone, Board, GOLDEN, MIDDLE, RED, SMALL, TITLE};
use super::master::{Campaign, Outcome, View, CARD, COMMANDS};
use super::menu::shine;
use super::performance::Shot;
use super::Play;
use crate::rules::master::{self, road, Dungeon, HEIGHT, HEROES, PLACES};
use crate::rules::Fight;
use anyhow::Result;
use kumite_sdk::ui::{Color32 as C, Painter};

/// The records of its pictures: the world's map, places' pictures, signs, and the first of the areas', chapters' names',
/// scenarios' and dungeons'.
const WORLD: usize = 204;
const VIEWS: usize = 206;
const SIGNS: usize = 208;
const AREAS: usize = 209;
const NAMES: usize = 225;
const SCENES: usize = 278;
const DUNGEONS: usize = 250;
/// The signs.
const FRAME: usize = 0;
const PULSE: usize = 1;
const WIDE: usize = 2;
const BOSS: usize = 4;
const DOOR: usize = 5;
const LINK: usize = 11;
const SHADOW: usize = 18;
const FIRST: usize = 59;
/// A mission's lines that are seen at once, and those of the shop and of the weapons.
pub(super) const LINES: usize = 7;
const SHELF: usize = 8;
const RACK: usize = 7;

const YELLOW: [u8; 4] = [0x80, 0x80, 0, 0x80];
const ORANGE: [u8; 4] = [0x80, 0x4c, 0x0c, 0x80];
const TEAL: [u8; 4] = [0, 0x80, 0x80, 0x80];
fn ink([r, g, b, a]: [u8; 4]) -> C {
    tone(r, g, b, a)
}
/// The chosen line's.
fn chosen(time: f32) -> C {
    tone(0x80, 0x80, (64. - 64. * (time * 0.1).cos()) as u8, 0x80)
}
fn pulse(time: f32) -> u8 {
    (32. - 32. * (time * 0.1).cos()) as u8
}

/// A window the map is still seen through.
fn pane(b: &Board<'_>, [x, y, right, bottom]: [f32; 4]) {
    for i in 0..16 {
        let at = |i: usize| y + (bottom - y) * i as f32 / 16.;
        let part = |v: f32| (v * (i as f32 + 0.5) / 16.) as u8;
        b.fill([x, at(i), right, at(i + 1)], flat(0, part(19.), part(89.), 0x66));
    }
    let grey = flat(0x66, 0x66, 0x66, 0x33);
    for (w, color) in [(1., grey), (0., C::WHITE), (-2., grey)] {
        let [l, t, r, u] = [x - w, y - w, right + w, bottom + w];
        let wide = if color == C::WHITE { 2. } else { 1. };
        b.fill([l, t, r, t + wide], color);
        b.fill([l, u - wide, r, u], color);
        b.fill([l, t + wide, l + wide, u - wide], color);
        b.fill([r - wide, t + wide, r, u - wide], color);
    }
}
pub(super) fn heading(b: &mut Board<'_>, text: &str) {
    let brown = flat(0x3c, 0x1a, 5, 0x66);
    let [beyond, _] = b.beyond();
    b.fill([-beyond, 24., 160., 56.], brown);
    b.fade([320., 24., 160., 56.], true, brown);
    b.text(MIDDLE, -1, [22., 29.], 1., C::WHITE, text);
}
/// The band at the foot: what is chosen, and what the buttons (0 square, 1 triangle, 2 cross) do.
pub(super) fn foot(b: &Board<'_>, help: &str, buttons: &[(usize, &str)]) {
    let [beyond, _] = b.beyond();
    let two = help.contains('\n');
    b.fill([-beyond, if two { 370. } else { 392. }, 640. + beyond, 424.], flat(0, 0, 0, 0x66));
    b.lines([20., if two { 377. } else { 397. }], 20., C::WHITE, help);
    let mut right = 620.;
    for &(button, label) in buttons.iter().rev() {
        let x = right - b.width(SMALL, 1., label);
        b.text(SMALL, -1, [x, 397.], 1., C::WHITE, label);
        b.button(button, [x - 20.5, 395.5]);
        right = x - 24.;
    }
}
fn purse(b: &Board<'_>, xp: u32, gold: u32) {
    pane(b, [417., 25., 615., 75.]);
    for (y, what, n) in [(31., "Exp", xp), (50., "Gold", gold)] {
        b.text(MIDDLE, -1, [421., y], 1., C::WHITE, what);
        b.text(MIDDLE, 1, [600., y], 1., C::WHITE, &n.to_string());
    }
}
/// The player's fighter, class and weapon.
fn bearer(b: &mut Board<'_>, game: &Play) -> Result<()> {
    let (c, hero) = (&game.campaign, game.picks[0]);
    pane(b, [85., 305., 555., 375.]);
    let tile = super::menu::tile(hero, game.outfits[0]);
    b.tile(tile, [92., 312., 147.8, 367.8], C::WHITE)?;
    let level = c.profile.level();
    b.text(MIDDLE, -1, [153., 310.], 1., C::WHITE, game.hero());
    let lv = format!("Lv.{level}");
    b.text(SMALL, -1, [152., 332.], 1., ink(YELLOW), &lv);
    b.text(SMALL, -1, [152. + b.width(SMALL, 1., &lv) + 12., 332.], 1., C::WHITE, c.book.atlas.rank(level));
    if let Some(name) = c.book.weapons[hero].get(c.profile.weapon(hero)) {
        b.text(SMALL, -1, [153., 349.], 1., C::WHITE, name);
    }
    Ok(())
}
/// Where in the bank of small pictures an arena's view is.
fn view([arena, variant]: [u8; 2]) -> usize {
    match (arena, variant & 1) {
        (12, 1) => 16,
        (13, 1) => 17,
        (14, 1) => 20,
        (15 | 16, _) => usize::from(arena) - 1,
        _ => usize::from(arena.clamp(1, 14)) - 1,
    }
}
fn arrow(b: &Board<'_>, [x, y]: [f32; 2], way: usize, time: f32) {
    let far = 48.5 + 1.5 * (time * 0.1).sin();
    let [dx, dy] = [[0., -1.], [0., 1.], [-1., 0.], [1., 0.]][way];
    let at = |along: f32, aside: f32| b.rect([x + dx * along + dy * aside, y + dy * along + dx * aside, 0., 0.]).min;
    b.p.polygon(vec![at(far, 0.), at(far - 10.5, 6.), at(far - 10.5, -6.)], C::from_rgb(0, 0, 255));
    b.p.polygon(vec![at(far - 1., 0.), at(far - 8., 4.), at(far - 8., -4.)], C::from_rgb(0, 255, 255));
}

fn world(b: &mut Board<'_>, c: &Campaign, time: f32) -> Result<()> {
    b.image(WORLD, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    let here = c.chapter();
    for (n, region) in c.book.atlas.regions.iter().enumerate().filter(|(n, _)| c.reached(*n)) {
        let [x, y] = region.at;
        if n == here {
            b.image(SIGNS, WIDE, [x - 64., y - 32., x + 65., y + 33.], [0., 0., 128., 64.], C::WHITE)?;
            b.light(SIGNS, WIDE + 1, [x - 64., y - 32., x + 65., y + 33.], [0., 0., 128., 64.], tone(0x80, 0x80, 0x80, pulse(time)))?;
        }
        b.image(SIGNS, SHADOW, [x - 27., y - 27., x + 33., y + 33.], [0., 0., 64., 64.], tone(0x80, 0x80, 0x80, 0x60))?;
        let [done, all] = c.profile.tally(n, false);
        b.image(SIGNS, if done == all { 17 } else { 15 }, [x - 19., y - 19., x + 20., y + 20.], [0., 0., 32., 32.], C::WHITE)?;
    }
    Ok(())
}
fn region(b: &mut Board<'_>, c: &Campaign) {
    let here = c.chapter();
    let [x, y] = c.book.atlas.regions[here].window;
    pane(b, [x, y, x + 168., y + 104.]);
    b.text(MIDDLE, 0, [x + 84., y + 9.], 1., C::WHITE, &c.book.map[here]);
    let extra = c.profile.tally(here, true)[0] > 0;
    let [done, all] = c.profile.tally(here, extra);
    b.text(MIDDLE, 0, [x + 84., y + 43.5], 0.8, C::WHITE, &format!("Mission {done}/{all}"));
    if done == all {
        b.text(MIDDLE, 0, [x + 84., y + 69.], 0.8, ink(YELLOW), "Complete");
    }
}
fn area(b: &mut Board<'_>, c: &Campaign, tick: usize, time: f32) -> Result<()> {
    let (chapter, here, places) = (c.chapter(), c.place(), &c.book.atlas.places);
    b.image(AREAS + chapter, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    // the open roads, those that come from the areas beside this one too
    for (from, place) in places.iter().enumerate() {
        for way in 0..4 {
            let (Some(to), Some(bends)) = (place.next[way], place.bends[way]) else { continue };
            let ends = [from, to].map(master::chapter);
            if !ends.contains(&chapter) || !c.profile.open(from) || !c.profile.open(to) {
                continue;
            }
            let aside = [[0., -448.], [0., 448.], [-640., 0.], [640., 0.]][way];
            let shift = |other: usize, sign: f32| if other == chapter { [0.; 2] } else { aside.map(|v: f32| v * sign) };
            let put = |id: usize, [dx, dy]: [f32; 2]| [places[id].at[0] + dx, places[id].at[1] + dy];
            let into = places[to].next.iter().position(|&n| n == Some(from)).unwrap_or(way ^ 1);
            let points = road([put(from, shift(ends[0], -1.)), put(to, shift(ends[1], 1.))], [way, into], bends);
            for (i, [x, y]) in points.into_iter().enumerate() {
                if !(8. ..632.).contains(&x) || !(8. ..440.).contains(&y) {
                    continue;
                }
                let at = [x - 8., y - 8., x + 9., y + 9.];
                let light = 64. + 64. * (36. * i as f32 - 5. * tick as f32).to_radians().cos();
                b.image(SIGNS, 55, at, [0., 0., 16., 16.], C::WHITE)?;
                b.image(SIGNS, 56, at, [0., 0., 16., 16.], tone(0x80, 0x80, 0x80, light as u8))?;
            }
        }
    }
    for way in (0..4).filter(|&way| places[here].next[way].is_some_and(|to| c.profile.open(to))) {
        arrow(b, places[here].at, way, time);
    }
    for id in master::stages(chapter).rev() {
        let [x, y] = places[id].at;
        let r = if id == here { 37.35 } else { 32. };
        let at = [x - r, y - r, x + r + 0.5, y + r + 0.5];
        let whole = [0., 0., 64., 64.];
        b.image(SIGNS, SHADOW, at.map(|v| v + 3.), whole, tone(0x80, 0x80, 0x80, 0x60))?;
        let sign = 18 + usize::from(c.book.missions[id].arena[0]) + if c.profile.done(id) { 18 } else { 0 };
        b.image(SIGNS, sign, at, whole, if id == here { C::WHITE } else { tone(0x40, 0x40, 0x40, 0x80) })?;
        if id == here {
            b.light(SIGNS, PULSE, at, whole, tone(0x80, 0x80, 0x80, pulse(time)))?;
            b.image(SIGNS, FRAME, at, whole, C::WHITE)?;
        }
    }
    Ok(())
}
fn place(b: &mut Board<'_>, c: &Campaign) -> Result<()> {
    let mission = &c.book.missions[c.place()];
    let [x, y] = mission.window;
    let label = &c.book.labels[16 + c.place()];
    pane(b, [x, y, x + 222., y + 126.]);
    b.image(VIEWS, view(mission.arena), [x + 22., y + 15., x + 199., y + 88.], [0., 0., 176., 72.], C::WHITE)?;
    let top = if label.contains('\n') { 88. } else { 93. };
    for (i, line) in label.lines().enumerate() {
        b.text(SMALL, 0, [x + 111., y + top + 16. * i as f32], 1., C::WHITE, line.trim());
    }
    Ok(())
}
/// How many ways the mission's explanation can be scrolled.
pub(super) fn told(c: &Campaign) -> usize {
    (c.book.tales[c.index].lines().count() + 1).saturating_sub(LINES).max(1)
}
/// `free`: another mission of the place may be chosen.
pub(super) fn mission(b: &mut Board<'_>, c: &Campaign, first: usize, free: bool) -> Result<()> {
    let (id, now) = (c.index, &c.book.missions[c.index]);
    pane(b, [73., 81., 567., 363.]);
    b.image(VIEWS, view(now.arena), [84., 90., 261., 163.], [0., 0., 176., 72.], C::WHITE)?;
    let [wins, tries] = c.profile.record(id);
    b.text(SMALL, 0, [172., 144.], 1., ink(YELLOW), &format!("Record {wins}/{tries}"));
    b.text(SMALL, -1, [97., 168.], 1., ink(TEAL), &c.book.map[16 + c.place()]);
    b.coded([271., 89.], 20., ink(ORANGE), &c.book.objectives[id]);
    b.fill([84., 196., 556., 198.], C::WHITE);
    let lines: Vec<_> = c.book.tales[id].lines().collect();
    for (i, line) in lines.iter().skip(first).take(LINES).enumerate() {
        b.coded([102., 209. + 20. * i as f32], 20., C::WHITE, line);
    }
    if id >= PLACES && first == 0 {
        b.text(SMALL, 0, [320., 229.], 1., C::WHITE, "Extra Mission");
    }
    if first > 0 {
        b.text(MIDDLE, 0, [320., 188.], 1., C::WHITE, "\u{6}");
    }
    if first + LINES < lines.len() {
        b.text(MIDDLE, 0, [320., 350.], 1., C::WHITE, "\u{7}");
    }
    if free && c.profile.open(PLACES + c.place()) {
        let (way, x) = if id < PLACES { ("\u{1}", 578.) } else { ("\u{3}", 60.) };
        b.text(MIDDLE, 0, [x, 212.], 1., C::WHITE, way);
    }
    Ok(())
}
fn commands(b: &mut Board<'_>, row: usize, time: f32) {
    pane(b, [213.5, 93., 426.5, 251.]);
    b.text(MIDDLE, 0, [320., 100.], 1., tone(0x78, 0x30, 0x18, 0x80), "Command Menu");
    b.fill([220.5, 122., 420.5, 123.], C::WHITE);
    let y = 125. + 24. * row as f32;
    shine(b, [219.5, y, 420.5, y + 23.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
    for (i, (name, _)) in COMMANDS.iter().enumerate() {
        let color = if i == row { chosen(time) } else { tone(0x7c, 0x7c, 0x7c, 0x80) };
        b.text(MIDDLE, 0, [320., 125. + 24. * i as f32], 1., color, name);
    }
}
/// The first line of a long list that is seen, the chosen one among them.
fn top(row: usize, rows: usize, seen: usize) -> usize {
    row.saturating_sub(seen - 2).min(rows.saturating_sub(seen))
}
fn weapons(b: &mut Board<'_>, c: &Campaign, hero: usize, row: usize, time: f32) {
    let arms = c.arms(hero);
    pane(b, [-17., 89., 365., 295.]);
    pane(b, [377., 89., 655., 295.]);
    let first = top(row, arms.len(), RACK);
    for (i, &item) in arms.iter().enumerate().skip(first).take(RACK) {
        let y = 109. + 24. * (i - first) as f32;
        let owned = c.profile.owned(hero, item);
        if i == row {
            shine(b, [378., y - 1., 654., y + 23.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
            let about = if owned { &c.book.about[hero][item] } else { "??????????" };
            b.lines([186., 209.], 20., C::WHITE, about);
        }
        let color = if !owned {
            tone(0x4c, 0x4c, 0x4c, 0x80)
        } else if i == row {
            chosen(time)
        } else {
            C::WHITE
        };
        b.text(SMALL, -1, [404., y], 1., color, if owned { &c.book.weapons[hero][item] } else { "???" });
    }
    if first + RACK < arms.len() {
        b.text(MIDDLE, 0, [492., 282.], 1., C::WHITE, "\u{7}");
    }
}
fn shop(b: &mut Board<'_>, game: &Play, row: usize, asked: Option<usize>, time: f32) {
    let (c, stock) = (&game.campaign, game.stock());
    let name = |slot: usize| {
        let s = game.names[slot].to_lowercase();
        s.split(' ').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")
    };
    let cannot = |slot, item, price| c.profile.owned(slot, item) || c.profile.gold < price;
    if let Some(answer) = asked {
        let (slot, item, _) = stock[row];
        pane(b, [113., 113., 527., 247.]);
        b.text(SMALL, 0, [320., 126.], 1., ink(ORANGE), &c.book.weapons[slot][item]);
        b.text(SMALL, 0, [320., 154.], 1., C::WHITE, "Purchase?");
        b.fill([124., 182., 516., 184.], C::WHITE);
        let y = 190. + 28. * answer as f32;
        shine(b, [114., y - 2., 526., y + 22.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
        for (i, text) in ["Purchase", "Cancel"].into_iter().enumerate() {
            b.text(SMALL, 0, [320., 190. + 28. * i as f32], 1., if i == answer { chosen(time) } else { C::WHITE }, text);
        }
        foot(b, &format!("This is a weapon for {}.", name(slot)), &[(2, "Confirm"), (1, "Close")]);
        return;
    }
    pane(b, [33., 73., 607., 295.]);
    let first = top(row, stock.len(), SHELF);
    for (i, &(slot, item, price)) in stock.iter().enumerate().skip(first).take(SHELF) {
        let y = 93. + 24. * (i - first) as f32;
        if i == row {
            shine(b, [34., y - 1., 606., y + 23.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
        }
        let color = if cannot(slot, item, price) {
            tone(0x4c, 0x4c, 0x4c, 0x80)
        } else if i == row {
            chosen(time)
        } else {
            C::WHITE
        };
        b.text(SMALL, -1, [60., y], 1., color, &format!("{} ({})", c.book.weapons[slot][item], name(slot)));
        let worth = if c.profile.owned(slot, item) { "Sold Out".into() } else { format!("{price} Gold") };
        b.text(SMALL, 1, [592., y], 1., color, &worth);
    }
    if first + SHELF < stock.len() {
        b.text(MIDDLE, 0, [320., 283.], 1., C::WHITE, "\u{7}");
    }
    match stock.get(row) {
        Some(&(slot, item, price)) if !cannot(slot, item, price) => foot(b, &format!("This is a weapon for {}.", name(slot)), &[(2, "Purchase"), (1, "Close")]),
        _ => foot(b, "You cannot purchase this item.", &[(1, "Close")]),
    }
}
fn heroes(b: &mut Board<'_>, game: &Play, cell: usize) -> Result<()> {
    b.image(WORLD, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    heading(b, "Character Select");
    pane(b, [133., 89., 507., 375.]);
    for (i, &fighter) in HEROES.iter().enumerate() {
        let r = if i == cell { 4.5 } else { 0. };
        let (x, y) = (147. + 72. * (i % 5) as f32, 112. + 64. * (i / 5) as f32);
        let at = [x - r, y - r, x + 55.8 + r, y + 55.8 + r];
        if game.available(fighter) {
            let outfit = if i == cell { game.outfits[0] } else { 0 };
            b.tile(super::menu::tile(fighter, outfit), at, C::WHITE)?;
        } else {
            b.tile(super::menu::LOCKED, at, C::WHITE)?;
        }
    }
    let (x, y) = (147. + 72. * (cell % 5) as f32, 112. + 64. * (cell / 5) as f32);
    b.image(SIGNS, FIRST, [x - 20.5, y - 18.5, x + 76.5, y + 62.5], [0., 0., 96., 80.], C::WHITE)?;
    foot(b, "Select character.", &[(2, "Confirm"), (0, "Change Outfit")]);
    Ok(())
}
fn card(b: &mut Board<'_>, c: &Campaign, age: f32) -> Result<()> {
    let n = c.chapter();
    let seen = (age / 40.).min((CARD as f32 - age) / 40.).clamp(0., 1.);
    let tint = C::WHITE.gamma_multiply(seen);
    b.image(NAMES + n, 0, [192., 112., 449., 177.], [0., 0., 256., 64.], tint)?;
    b.fade([24., 183., 320., 185.], true, tint);
    b.fade([617., 183., 320., 185.], true, tint);
    b.text(MIDDLE, 0, [320., 199.], 1., C::WHITE.gamma_multiply(((age - 40.) / 40.).clamp(0., 1.).min(seen)), &c.book.titles[n]);
    Ok(())
}
fn story(b: &mut Board<'_>, c: &Campaign, page: usize) -> Result<()> {
    let (n, pages) = (c.chapter(), &c.book.story[c.chapter()]);
    // (some chapters share a picture)
    if b.image(SCENES + n, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE).is_err() {
        b.image(SCENES + n % 3, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    }
    heading(b, &format!("Chapter {}", n + 1));
    b.coded([28., 99.], 20., C::WHITE, &pages[page]);
    b.text(SMALL, -1, [529., 359.], 1., C::WHITE, &format!("({}/{} Page)", page + 1, pages.len()));
    let next = if page + 1 < pages.len() { "Next Page" } else { "Start Chapter" };
    let buttons = [(2, next), (1, "Previous Page")];
    foot(b, &format!("Scenario of Chapter {}.", n + 1), &buttons[..1 + usize::from(page > 0)]);
    Ok(())
}
fn dungeon(b: &mut Board<'_>, c: &Campaign, time: f32) -> Result<()> {
    let (Some(run), Some(d)) = (&c.run, &c.book.missions[c.index].dungeon) else { return Ok(()) };
    let record = DUNGEONS + usize::from(c.book.missions[c.index].arena[0] == 15);
    b.image(record, 0, [0., 0., 641., 449.], [0., 0., 640., 448.], C::WHITE)?;
    pane(b, [81., 87., 559., 377.]);
    let whole = [0., 0., 64., 64.];
    let been = |cell: usize| run.visited & (1 << cell) != 0;
    for cell in (0..d.rooms.len()).filter(|&cell| d.rooms[cell].is_some()) {
        let ways = [(0, -1), (0, 1), (-1, 0), (1, 0)].map(|(dx, dy)| d.neighbor(cell, dx, dy));
        if !been(cell) && !ways.iter().flatten().any(|&next| been(next)) {
            continue;
        }
        let [x, y] = middle(cell);
        for (way, at) in [(3, [x + 15.5, y - 8.5, x + 32.5, y + 8.5]), (1, [x - 8.5, y + 15.5, x + 8.5, y + 32.5])] {
            if ways[way].is_some_and(|next| been(cell) || been(next)) {
                b.image(SIGNS, LINK, at, [0., 0., 16., 16.], C::WHITE)?;
            }
        }
        let at = [x - 32.5, y - 32.5, x + 32.5, y + 32.5];
        b.image(SIGNS, room(d, cell, been(cell)), at, whole, C::WHITE)?;
        if cell == run.cursor && cell != run.position {
            b.image(SIGNS, 9, at, whole, tone(0x80, 0x80, 0x80, 2 * pulse(time)))?;
        }
        if cell == run.position {
            b.image(SIGNS, PULSE, at, whole, tone(0x80, 0x80, 0x80, pulse(time)))?;
            b.image(SIGNS, 6, at, whole, C::WHITE)?;
        }
    }
    heading(b, &c.book.map[16 + c.place()]);
    purse(b, c.profile.xp + run.xp, c.profile.gold + run.gold);
    foot(b, "Move to a new location.", &[(2, "Fight"), (1, "Area Map")]);
    Ok(())
}
/// A room's middle: the columns run to the right, their rooms from the foot up.
fn middle(cell: usize) -> [f32; 2] {
    [112.5 + 46. * (cell / HEIGHT) as f32, 116.5 + 46. * (HEIGHT - 1 - cell % HEIGHT) as f32]
}
fn room(d: &Dungeon, cell: usize, been: bool) -> usize {
    if cell == d.entry {
        DOOR
    } else if cell == d.boss {
        BOSS
    } else if been {
        7
    } else {
        8
    }
}
fn result(b: &mut Board<'_>, c: &Campaign, outcome: &Outcome, line: usize, age: f32) {
    heading(b, "Results");
    let text = outcome.lines[line];
    let color = if text.ends_with("FAILED") { RED } else { GOLDEN };
    let words: Vec<_> = text.splitn(2, ' ').collect();
    for (i, word) in words.iter().enumerate() {
        b.write(0, [320., 89. + 48. * i as f32], super::board::Style { face: TITLE, scale: [1.; 2], ink: color, color: C::WHITE, add: false }, word);
    }
    pane(b, [17., 297., 625., 409.]);
    let level = c.profile.level();
    for (what, at, field) in [("Class", [28., 319.], [105., 314., 592., 343.]), ("Exp", [47., 367.], [105., 362., 309., 392.]), ("Gold", [320., 367.], [383., 362., 592., 392.])] {
        b.text(MIDDLE, -1, at, 1., C::WHITE, what);
        let [x, y, right, bottom] = field;
        for edge in [[x, y, right, y + 1.], [x, bottom - 1., right, bottom], [x, y, x + 1., bottom], [right - 1., y, right, bottom]] {
            b.fill(edge, C::WHITE);
        }
    }
    b.text(SMALL, 0, [348.5, 318.], 1., ink(YELLOW), &format!("Lv.{level}   {}", c.book.atlas.rank(level)));
    // (what was won runs over to what is held)
    let part = if line > 0 { 1. } else { ((age - 60.) / 60.).clamp(0., 1.) };
    for ([held, won], right) in [(outcome.xp, 230.), (outcome.gold, 506.)] {
        b.text(MIDDLE, 1, [right, 367.], 0.8, C::WHITE, &(held + (won as f32 * part) as u32).to_string());
        b.text(MIDDLE, -1, [right + 7., 367.], 0.7, ink(YELLOW), &format!("+{won}"));
    }
}

/// The names of both at the foot of the picture: the player's class, a named opponent's title; with their weapons and bands
/// as they come in (`one`: only this side's).
fn bearers(b: &Board<'_>, game: &Play, one: Option<usize>) {
    let c = &game.campaign;
    let arms = game.mission_arms();
    for side in (0..2).filter(|&s| one.is_none_or(|o| o == s)) {
        let role = c.encounter().battles.get(c.wave).and_then(|battle| battle.role(&c.book.atlas.cast));
        let (name, title) = match role {
            _ if side == 0 => (game.hero().to_owned(), c.book.atlas.rank(c.profile.level())),
            Some(role) => (format!("<{}>", role.name), role.title.as_str()),
            None if one.is_some() => (game.names[game.picks[1]].clone(), ""),
            None => continue,
        };
        let (across, x, edge) = if side == 0 { (-1, 24., [-b.beyond()[0], 300.]) } else { (1, 616., [640. + b.beyond()[0], 340.]) };
        let (y, inks) = if one.is_some() {
            let color = if side == 0 { flat(0, 0, 0xa0, 0x70) } else { flat(0xa0, 0, 0, 0x70) };
            b.dim([edge[1], 328., edge[0], 409.], color);
            b.dim([edge[1], 358., edge[0], 409.], color);
            let weapon = c.book.weapons[game.picks[side]].get(arms[side]).map_or("", String::as_str);
            b.text(SMALL, across, [x, 375.], 1., C::WHITE, weapon);
            (336., [C::WHITE; 2])
        } else {
            (384., if side == 0 { [C::from_rgb(200, 220, 255), C::from_rgb(125, 160, 235)] } else { [C::from_rgb(255, 210, 210), C::from_rgb(235, 135, 135)] })
        };
        b.text(MIDDLE, across, [x, y], 1., inks[0], &name);
        b.text(SMALL, across, [x, y + 23.], 0.8, inks[1], title);
    }
}
/// Over a fighter's entrance: what the mission asks.
pub(super) fn entrance(b: &Board<'_>, game: &Play, shot: Shot) {
    if let Shot::Entrance(side) = shot {
        bearers(b, game, Some(side));
    }
    let aim = &game.campaign.book.objectives[game.campaign.index];
    let tall = 20. * aim.lines().count() as f32;
    pane(b, [128., 224. - tall * 0.5 - 19., 512., 224. + tall * 0.5 + 20.]);
    let wide = aim.lines().map(|l| b.width(SMALL, 1., l.trim_start_matches(['#', '1', '2']))).fold(0., f32::max);
    b.coded([320. - wide * 0.5, 215. - (tall - 20.) * 0.5], 20., ink(ORANGE), aim);
}
/// Over a mission's fight: the names, and how far its aim is reached.
pub(super) fn struggle(b: &mut Board<'_>, game: &Play, fight: &Fight) -> Result<()> {
    let Some(m) = &fight.mission else { return Ok(()) };
    let above = b.beyond()[1];
    for (i, x) in [238., 368.5].into_iter().enumerate() {
        let y = 49.5 - above;
        b.fill([x, y, x + 31.5, y + 30.5], C::from_rgb(200, 196, 200));
        b.face(super::menu::tile(game.picks[i], game.outfits[i]), [x + 2., y + 1.5, x + 29.5, y + 29.], i == 1)?;
        if fight.actors[i].life == 0 {
            for ends in [[x + 2.5, x + 29.], [x + 29., x + 2.5]] {
                let at = |x: f32, y: f32| b.rect([x, y, x, y]).min;
                b.p.line([at(ends[0], y + 2.), at(ends[1], y + 28.5)], b.rect([0., 0., 3., 1.]).width(), C::RED);
            }
        }
    }
    bearers(b, game, None);
    let count = |what: &str, n: String| {
        b.write(0, [320., 80.], super::board::Style { face: TITLE, scale: [0.6; 2], ink: super::board::ROSE, color: C::WHITE, add: false }, what);
        b.text(MIDDLE, 0, [320., 107.], 1., C::WHITE, &n);
    };
    if let Some(lesson) = m.lesson {
        let text = &game.campaign.book.lesson[lesson.text(fight.result == Some(1))];
        let bottom = 319. + 20. * text.lines().count() as f32;
        let dark = flat(0, 0, 0, 0x50);
        b.dim([60., 316., 150., bottom + 3.], dark);
        b.fill([150., 316., 490., bottom + 3.], dark);
        b.dim([580., 316., 490., bottom + 3.], dark);
        b.taught(318., ink(YELLOW), text);
        if lesson.talks() && fight.opening == 0 && fight.result.is_none() && super::hud::blinks(game.tick) {
            b.spaced(SMALL, 0, [320., 410.], "PRESS START TO SKIP");
        }
    } else if m.wall_goal() || m.air_goal() {
        count("ATTACK COUNT", m.goal_hits.to_string());
    } else if m.id % PLACES == 3 {
        count("ATTACK COUNT", format!("{}/20", m.hits));
    } else if m.id % PLACES == 10 {
        // (the original's sign on the bearer is not known)
        count("BOMB", format!("{}P", m.bomb + 1));
    }
    Ok(())
}

pub(super) fn paint(game: &mut Play, p: &Painter) -> Result<()> {
    let mut art = std::mem::take(&mut game.art);
    let shown = screen(game, &mut Board::new(p, &mut art, &game.root));
    game.art = art;
    shown
}
/// A question with its two answers.
fn ask(b: &mut Board<'_>, [x, y, right, bottom]: [f32; 4], question: &str, row: usize, time: f32) {
    pane(b, [x, y, right, bottom]);
    for (i, line) in question.lines().enumerate() {
        b.text(SMALL, 0, [320., y + 14. + 20. * i as f32], 1., C::WHITE, line);
    }
    b.fill([x + 9., bottom - 60., right - 9., bottom - 58.], C::WHITE);
    let line = |i: usize| bottom - 49. + 24. * i as f32;
    shine(b, [x + 1., line(row) - 2., right - 1., line(row) + 21.], time, C::from_rgb(0xcc, 0xcc, 0xcc));
    for (i, text) in ["Yes", "No"].into_iter().enumerate() {
        b.text(SMALL, 0, [320., line(i)], 1., if i == row { chosen(time) } else { C::WHITE }, text);
    }
}
fn screen(game: &Play, b: &mut Board<'_>) -> Result<()> {
    let c = &game.campaign;
    let time = game.tick.wrapping_sub(c.since) as f32;
    if let (View::Result(line), Some(outcome)) = (c.view, &c.outcome) {
        result(b, c, outcome, line, time);
        return Ok(());
    }
    b.p.rect_filled(b.p.screen, 0., C::BLACK);
    let n = c.chapter();
    let title = format!("Chapter {}{{{}}}", n + 1, c.book.map[n]);
    match c.view {
        View::Name(at) => {
            super::menu::entry(b, game.tick)?;
            return super::naming::keyboard(b, &c.naming, Some(at), game.tick as f32);
        }
        View::Sign(answer) => {
            super::menu::entry(b, game.tick)?;
            super::naming::keyboard(b, &c.naming, None, game.tick as f32)?;
            super::naming::sign(b, &c.naming, c.profile.started(), answer, time);
            return Ok(());
        }
        View::Tutorial(page) => return super::naming::tutorial(b, c, page),
        View::Wager(row) => {
            area(b, c, game.tick, game.tick as f32)?;
            ask(b, [73., 101., 567., 295.], &c.book.wager[0].replace("%d", &c.stake().to_string()), row, time);
            heading(b, &title);
            purse(b, c.profile.xp, c.profile.gold);
            foot(b, &c.book.wager[1 + row].replace("%d", &(c.stake() * [2, 1][row]).to_string()), &[(2, "Confirm")]);
            return Ok(());
        }
        View::Heroes(cell) => return heroes(b, game, cell),
        View::Card => return card(b, c, time),
        View::Story(page) => return story(b, c, page),
        View::Dungeon | View::Leave(_) => {
            dungeon(b, c, time)?;
            if let View::Leave(row) = c.view {
                ask(b, [175., 151., 465., 275.], "Exit Dungeon and return\nto the Area Map?", row, time);
            }
            return Ok(());
        }
        _ if c.world => world(b, c, game.tick as f32)?,
        _ => area(b, c, game.tick, game.tick as f32)?,
    }
    let name = match c.view {
        View::Weapons(_) => "Weapon Select",
        View::Shop(..) | View::Bought(..) => "Shop",
        _ if c.world => "World Map",
        _ => &title,
    };
    match c.view {
        View::World => {
            region(b, c);
            foot(b, &format!("Chapter {}, {{{}}}, selected.", n + 1, c.book.map[n]), &[(2, "Move"), (0, "Scenario")]);
        }
        View::Area => {
            place(b, c)?;
            if let Some(news) = c.news.first() {
                foot(b, news, &[(2, "Close")]);
            } else {
                foot(b, &format!("Stage {}, {{{}}},\nselected.", master::number(c.index), c.book.map[16 + c.place()]), &[(2, "Explanation"), (1, "World Map")]);
            }
        }
        View::Mission(first) => {
            mission(b, c, first, true)?;
            foot(b, "The battle will begin after the mission\nexplanation.", &[(2, "Fight"), (1, "Close")]);
        }
        View::Menu(row) => {
            bearer(b, game)?;
            commands(b, row, time);
            foot(b, COMMANDS[row].1, &[(2, "Confirm"), (1, "Close")]);
        }
        View::Exit(row) => {
            ask(b, [211., 103., 429., 261.], "Return to the Title\nScreen?", row, time);
            foot(b, if row == 0 { COMMANDS[4].1 } else { COMMANDS[0].1 }, &[(2, "Confirm"), (1, "Close")]);
        }
        View::Weapons(row) => {
            weapons(b, c, game.picks[0], row, time);
            bearer(b, game)?;
            foot(b, "Select weapon.", &[(2, "Confirm"), (1, "Cancel")]);
        }
        View::Shop(row, asked) => {
            shop(b, game, row, asked, time);
            bearer(b, game)?;
        }
        View::Bought(row, item) => {
            let slot = game.stock().get(row).map_or(0, |s| s.0);
            b.text(SMALL, 0, [320., 347.], 1., ink(TEAL), &format!("Purchased {}.", c.book.weapons[slot][item]));
        }
        _ => {}
    }
    heading(b, name);
    purse(b, c.profile.xp, c.profile.gold);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_chosen_line_is_always_seen() {
        for rows in 0..30 {
            for row in 0..rows {
                let first = top(row, rows, SHELF);
                assert!((first..first + SHELF).contains(&row));
            }
        }
    }
    #[test]
    fn a_dungeons_rooms_lie_as_filmed() {
        // Minkar Mine's entrance, and the first room to its right
        assert_eq!((middle(2 * HEIGHT + 3), middle(3 * HEIGHT + 3)), ([204.5, 208.5], [250.5, 208.5]));
    }
}
