use super::menu::{backs, confirms, moved};
use super::naming::{typed, Typed};
use super::{cinema, Key, Play, Screen, Series, STAGES};
use crate::rules::{
    master::{self, Book, Progress, COUNT, HEROES, PLACES},
    Fight, LIFE,
};
use anyhow::Result;
use std::path::Path;

pub(super) struct Run {
    pub cursor: usize,
    pub position: usize,
    pub visited: u64,
    pub gold: u32,
    pub xp: u32,
}
/// What Weapon Master shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum View {
    /// A new game's name: the chosen key, and whether it is right (0: yes).
    Name([usize; 2]),
    Sign(usize),
    Tutorial(usize),
    /// Its Character Select: the grid's cell.
    Heroes(usize),
    /// A chapter's title, and its scenario's page.
    Card,
    Story(usize),
    World,
    Area,
    /// A mission's text from this line on.
    Mission(usize),
    Menu(usize),
    /// Out of the mode? 0: yes.
    Exit(usize),
    Weapons(usize),
    /// The line, and the answer (0: yes) once it is asked whether to buy.
    Shop(usize, Option<usize>),
    Bought(usize, usize),
    Dungeon,
    /// Out of the dungeon? 0: yes.
    Leave(usize),
    /// On to a round that doubles the prize? 0: yes.
    Wager(usize),
    /// How the mission ended: which of the lines.
    Result(usize),
}
/// `xp` and `gold`: what was held before, and what came to it.
pub(super) struct Outcome {
    pub lines: Vec<&'static str>,
    pub xp: [u32; 2],
    pub gold: [u32; 2],
}
pub(super) struct Campaign {
    pub run: Option<Run>,
    remaining: usize,
    pub book: Book,
    pub profile: Progress,
    pub naming: String,
    /// The last mission was won for the first time.
    finale: bool,
    pub index: usize,
    pub view: View,
    /// Behind the menus: the world's map and not the area's.
    pub world: bool,
    /// The tick the view changed at.
    pub since: usize,
    pub outcome: Option<Outcome>,
    /// The roads that have just opened.
    pub news: Vec<String>,
    pub wave: usize,
    pub life: i32,
}
/// The Command Menu's lines and what they are for.
pub(super) const COMMANDS: [(&str, &str); 5] =
    [("Close", "Close this menu."), ("Weapon Select", "Change weapon."), ("Character Select", "Change character."), ("Shop", "Buy weapons and items."), ("Exit", "Return to the Title Screen.")];
/// The ticks of a chapter's title.
pub(super) const CARD: usize = 200;
/// The last mission of the last chapter, and the places whose prize doubles with every round.
const LAST: usize = 38;
const DOUBLED: [usize; 3] = [18, 50, 53];
/// What a lost mission still gives, of each.
const CONSOLATION: u32 = 100;

impl Campaign {
    pub fn new(root: &Path) -> Result<Self> {
        let book = Book::read(root)?;
        let mut profile: Progress = crate::saved("weapon_master");
        profile.restore_prizes(&book);
        let index = (0..COUNT).find(|&id| profile.open(id) && !profile.done(id)).unwrap_or_default();
        Ok(Self { book, run: None, remaining: 0, profile, naming: String::new(), finale: false, index, view: View::World, world: true, since: 0, outcome: None, news: Vec::new(), wave: 0, life: LIFE })
    }
    /// The gold that is won so far.
    pub fn stake(&self) -> u32 {
        self.encounter().gold << if DOUBLED.contains(&self.place()) { self.wave } else { 0 }
    }
    pub fn place(&self) -> usize {
        self.index % PLACES
    }
    pub fn chapter(&self) -> usize {
        master::chapter(self.index)
    }
    pub fn reached(&self, chapter: usize) -> bool {
        master::stages(chapter).any(|id| self.profile.open(id))
    }
    /// The weapons a fighter's list has: the outfits' two first are one.
    pub fn arms(&self, hero: usize) -> Vec<usize> {
        (0..self.book.weapons[hero].len()).filter(|&i| i != 1).collect()
    }
    /// To the place `way` (up, down, left, right) of this one, if a road is open.
    fn travel(&mut self, way: usize) -> bool {
        let Some(next) = self.book.atlas.places[self.place()].next[way].filter(|&n| self.profile.open(n)) else { return false };
        let from = self.chapter();
        self.index = next;
        self.chapter() != from
    }
    /// To the chapter `way` of this one on the world's map, or past those that are not reached.
    fn cross(&mut self, way: usize) {
        let mut n = self.chapter();
        for _ in 0..self.book.atlas.regions.len() {
            let Some(next) = self.book.atlas.regions[n].next[way] else { return };
            n = next;
            if let Some(id) = master::stages(n).find(|&id| self.profile.open(id)) {
                self.index = id;
                return;
            }
        }
    }
    /// What the chapter's shop sells to the fighters who are there.
    pub fn stock(&self, available: impl Fn(usize) -> bool) -> Vec<(usize, usize, u32)> {
        master::stock(self.index).into_iter().filter(|s| available(s.0)).collect()
    }
    pub fn encounter(&self) -> &master::Encounter {
        let mission = &self.book.missions[self.index];
        if let (Some(d), Some(run)) = (&mission.dungeon, &self.run)
            && let Some(room) = &d.rooms[run.cursor]
            && !room.battles.is_empty()
        {
            return room;
        }
        &mission.encounter
    }

    pub fn configure(&self, fight: &mut Fight, auto_cpu: bool) {
        let b = self.encounter().battles[self.wave];
        let life = if self.wave == 0 && self.run.is_none() && b.hp[0] > 0 { b.hp[0] } else { self.life };
        let hp = [life, if b.hp[1] > 0 { b.hp[1] } else { LIFE }];
        let frames = b.seconds * 60 + if b.add_time { self.remaining } else { 0 };
        if auto_cpu {
            fight.cpu_profile(b.difficulty);
        }
        master::Challenge::configure(fight, self.index, frames, hp);
    }

    pub(super) fn begin(&mut self) {
        self.wave = 0;
        self.life = LIFE;
        self.remaining = 0;
        self.run = self.book.missions[self.index].dungeon.as_ref().map(|d| Run { position: d.entry, cursor: d.entry, visited: 1 << d.entry, gold: 0, xp: 0 });
    }

    /// In the dungeon. True: into the room's fight.
    fn navigate(&mut self, key: Key) -> bool {
        let Some(run) = self.run.as_mut() else { return false };
        let Some(d) = &self.book.missions[self.index].dungeon else { return false };
        let (dx, dy) = match key {
            Key::Up => (0, -1),
            Key::Down => (0, 1),
            Key::Left => (-1, 0),
            Key::Right => (1, 0),
            _ => return confirms(key) && run.cursor != run.position,
        };
        if let Some(next) = d.neighbor(run.position, dx, dy) {
            run.cursor = next;
            if run.visited & (1 << next) != 0 {
                run.position = next;
            }
        } else {
            run.cursor = run.position;
        }
        false
    }
}
fn way(key: Key) -> Option<usize> {
    [Key::Up, Key::Down, Key::Left, Key::Right].iter().position(|&k| k == key)
}
impl Play {
    /// Into Weapon Master, or back from a fight.
    pub(super) fn master_home(&mut self) {
        self.screen = Screen::Master;
        self.ready = [false; 2];
        self.campaign.outcome = None;
        let view = match self.campaign.profile.hero {
            _ if self.campaign.run.is_some() => View::Dungeon,
            Some((fighter, outfit)) if self.available(fighter.into()) => {
                self.pick(0, fighter.into());
                self.outfits[0] = outfit.into();
                if self.campaign.world {
                    View::World
                } else {
                    View::Area
                }
            }
            _ => View::Heroes(self.cell()),
        };
        self.show(view);
    }
    /// Asks for a new game's name.
    pub(super) fn master_new(&mut self) {
        self.screen = Screen::Master;
        self.campaign.naming.clear();
        self.show(View::Name([0; 2]));
    }
    /// The name was right: what was held is gone, and the story begins.
    fn master_begin(&mut self) {
        let c = &mut self.campaign;
        c.profile = Progress::default();
        c.profile.name = std::mem::take(&mut c.naming).trim().to_owned();
        c.profile.restore_prizes(&c.book);
        (c.index, c.run, c.world, c.outcome) = (0, None, true, None);
        c.news.clear();
        crate::keep("weapon_master", &c.profile);
        if !self.available(self.picks[0]) {
            self.pick(0, 0);
        }
        self.show(View::Tutorial(0));
        self.tell(0);
    }
    /// Weapon Master's opening or ending.
    fn tell(&mut self, which: usize) {
        self.cinema = cinema::Player::new(&self.root, cinema::Item::Tale(which)).ok();
    }
    /// What the player is called.
    pub(super) fn hero(&self) -> &str {
        let name = &self.campaign.profile.name;
        if name.is_empty() {
            &self.names[self.picks[0]]
        } else {
            name
        }
    }
    fn cell(&self) -> usize {
        HEROES.iter().position(|&f| f == self.picks[0]).unwrap_or_default()
    }
    fn show(&mut self, view: View) {
        (self.campaign.view, self.campaign.since) = (view, self.tick);
    }
    /// Onto the area's map; a chapter that is new is told first.
    fn enter_area(&mut self) {
        let chapter = self.campaign.chapter();
        self.campaign.world = false;
        if self.campaign.profile.enters(chapter) {
            crate::keep("weapon_master", &self.campaign.profile);
            self.show(View::Card);
        } else {
            self.show(View::Area);
        }
    }
    fn base(&mut self) {
        self.show(if self.campaign.world { View::World } else { View::Area });
    }
    /// What changes by itself.
    pub(super) fn master_tick(&mut self) {
        let c = &self.campaign;
        let age = self.tick.wrapping_sub(c.since);
        match c.view {
            View::Card if age >= CARD => self.show(View::Story(0)),
            View::Bought(row, _) if age >= 120 => self.show(View::Shop(row, None)),
            _ => {}
        }
    }
    pub(super) fn master_menu(&mut self, key: Key) -> bool {
        let hero = self.picks[0];
        let (ok, back) = (confirms(key), backs(key));
        // (Start opens the menu over the maps; the first button is for more there)
        let menu = key == Key::Start;
        let step = if ok { 2 } else { usize::from(back) };
        match (self.campaign.view, step) {
            (View::Name(mut at), _) => {
                let did = typed(&mut at, &mut self.campaign.naming, key);
                self.campaign.view = View::Name(at);
                match did {
                    Typed::Still => {}
                    Typed::Done => self.show(View::Sign(usize::from(self.campaign.profile.started()))),
                    Typed::Leave => self.screen = Screen::Mode,
                }
            }
            (View::Sign(row), 0) if matches!(key, Key::Left | Key::Right) => self.campaign.view = View::Sign(1 - row),
            (View::Sign(0), 2) => self.master_begin(),
            (View::Sign(_), 1 | 2) => self.show(View::Name([0; 2])),
            (View::Tutorial(page), 2) if page + 1 < self.campaign.book.tutorial.len() => self.show(View::Tutorial(page + 1)),
            (View::Tutorial(_), 2) => self.show(View::Heroes(self.cell())),
            (View::Tutorial(page), 1) if page > 0 => self.show(View::Tutorial(page - 1)),
            (View::Heroes(cell), 0) => {
                if let Some(way) = way(key) {
                    let mut to = cell;
                    for _ in 0..HEROES.len() {
                        to = match way {
                            0 => (to + 15) % 20,
                            1 => (to + 5) % 20,
                            2 => to / 5 * 5 + (to + 4) % 5,
                            _ => to / 5 * 5 + (to + 1) % 5,
                        };
                        if self.available(HEROES[to]) {
                            break;
                        }
                    }
                    self.campaign.view = View::Heroes(to);
                    self.pick(0, HEROES[to]);
                }
            }
            (View::Heroes(_), 2) if key == Key::Button(0) => self.outfits[0] = (self.outfits[0] + 1) % crate::costume_count(&self.root, hero),
            (View::Heroes(_), 2) => {
                let first = self.campaign.profile.hero.is_none();
                self.campaign.profile.hero = Some((hero as u8, self.outfits[0] as u8));
                crate::keep("weapon_master", &self.campaign.profile);
                self.name = crate::voices::name(&self.root, hero, 0);
                if first && !self.campaign.profile.done(0) {
                    self.enter_area();
                } else {
                    self.base();
                }
            }
            (View::Heroes(_), _) => {
                if self.campaign.profile.hero.is_some() {
                    self.master_home();
                } else {
                    self.screen = Screen::Mode;
                }
            }
            (View::Card, 1 | 2) => self.show(View::Story(0)),
            (View::Story(page), 2) => {
                if page + 1 < self.campaign.book.story[self.campaign.chapter()].len() {
                    self.show(View::Story(page + 1));
                } else {
                    self.base();
                }
            }
            (View::Story(page), 1) if page > 0 => self.show(View::Story(page - 1)),
            (View::World | View::Area, _) if menu => self.show(View::Menu(0)),
            (View::World, 2) if key == Key::Button(0) => self.show(View::Story(0)),
            (View::World, 2) => self.enter_area(),
            (View::World, 0) => {
                if let Some(way) = way(key) {
                    self.campaign.cross(way);
                }
            }
            (View::Area, _) if !self.campaign.news.is_empty() => {
                self.campaign.news.remove(0);
            }
            (View::Area, 2) => self.show(View::Mission(0)),
            (View::Area, 1) => {
                self.campaign.world = true;
                self.show(View::World);
            }
            (View::Area, _) => {
                if way(key).is_some_and(|way| self.campaign.travel(way)) {
                    self.enter_area();
                }
            }
            (View::Mission(line), 0) => {
                let c = &mut self.campaign;
                let last = c.book.tales[c.index].lines().count().saturating_sub(super::atlas::LINES);
                let other = (c.index + PLACES) % COUNT;
                match key {
                    Key::Up => c.view = View::Mission(line.saturating_sub(1)),
                    Key::Down => c.view = View::Mission((line + 1).min(last)),
                    Key::Left | Key::Right if c.profile.open(other) => (c.index, c.view) = (other, View::Mission(0)),
                    _ => {}
                }
            }
            (View::Mission(_), 1) => {
                self.campaign.index %= PLACES;
                self.show(View::Area);
            }
            (View::Mission(_), _) => {
                self.campaign.begin();
                if self.campaign.run.is_none() {
                    self.mission_opponent();
                    return true;
                }
                self.show(View::Dungeon);
            }
            (View::Menu(row), 0) => self.campaign.view = View::Menu(moved(row, COMMANDS.len(), key)),
            (View::Menu(1), 2) => {
                let c = &self.campaign;
                let row = c.arms(hero).iter().position(|&i| i == c.profile.weapon(hero)).unwrap_or_default();
                self.show(View::Weapons(row));
            }
            (View::Menu(2), 2) => self.show(View::Heroes(self.cell())),
            (View::Menu(3), 2) => self.show(View::Shop(0, None)),
            (View::Menu(4), 2) => self.show(View::Exit(1)),
            (View::Exit(row), 0) => self.campaign.view = View::Exit(moved(row, 2, key)),
            (View::Exit(0), 2) => self.screen = Screen::Title,
            (View::Exit(_), _) => self.show(View::Menu(4)),
            (View::Menu(_), _) => self.base(),
            (View::Weapons(row), 0) => self.campaign.view = View::Weapons(moved(row, self.campaign.arms(hero).len().max(1), key)),
            (View::Weapons(row), 2) => {
                let c = &mut self.campaign;
                if c.arms(hero).get(row).is_some_and(|&item| c.profile.equip(hero, item)) {
                    crate::keep("weapon_master", &c.profile);
                    self.show(View::Menu(1));
                }
            }
            (View::Weapons(_), _) => self.show(View::Menu(1)),
            (View::Shop(row, asked), _) => {
                let stock = self.stock();
                let Some(&(slot, item, price)) = stock.get(row) else {
                    self.show(View::Menu(3));
                    return false;
                };
                let c = &mut self.campaign;
                let sells = !c.profile.owned(slot, item) && c.profile.gold >= price;
                match (asked, step) {
                    (None, 0) => c.view = View::Shop(moved(row, stock.len(), key), None),
                    (None, 2) if sells => c.view = View::Shop(row, Some(1)),
                    (None, 1) => self.show(View::Menu(3)),
                    (Some(answer), 0) => c.view = View::Shop(row, Some(moved(answer, 2, key))),
                    (Some(0), 2) => {
                        if c.profile.purchase(c.index, slot, item) {
                            crate::keep("weapon_master", &c.profile);
                            self.show(View::Bought(row, item));
                        }
                    }
                    _ => c.view = View::Shop(row, None),
                }
            }
            (View::Bought(row, _), 1 | 2) => self.show(View::Shop(row, None)),
            (View::Dungeon, 1) => self.show(View::Leave(1)),
            (View::Dungeon, _) => {
                if self.campaign.navigate(key) {
                    self.mission_opponent();
                    return true;
                }
            }
            (View::Leave(row), 0) => self.campaign.view = View::Leave(moved(row, 2, key)),
            (View::Leave(0), 2) => {
                self.campaign.run = None;
                self.campaign.index %= PLACES;
                self.show(View::Area);
            }
            (View::Leave(_), _) => self.show(View::Dungeon),
            (View::Wager(row), 0) => self.campaign.view = View::Wager(moved(row, 2, key)),
            (View::Wager(0), 2) => {
                self.next_wave(self.campaign.life);
                return true;
            }
            (View::Wager(1), 2) => self.succeed(),
            (View::Result(i), 1 | 2) if self.tick > self.campaign.since + 30 => {
                if self.campaign.outcome.as_ref().is_some_and(|o| i + 1 < o.lines.len()) {
                    self.show(View::Result(i + 1));
                } else {
                    self.leave();
                    self.announce();
                    if std::mem::take(&mut self.campaign.finale) {
                        self.tell(1);
                    }
                }
            }
            _ => {}
        }
        false
    }
    pub(super) fn stock(&self) -> Vec<(usize, usize, u32)> {
        self.campaign.stock(|slot| self.available(slot))
    }
    pub(super) fn mission_opponent(&mut self) {
        let c = &self.campaign;
        let battle = c.encounter().battles[c.wave];
        let mut foe = battle.opponent(self.picks[0], c.index * 7 + c.wave * 5 + c.run.as_ref().map_or(0, |r| r.cursor), &c.book.atlas.cast);
        // These locations constrain a random slot to an unlock opponent.
        if c.index == 6 {
            foe = 18;
        }
        if c.index == 45 + master::PLACES && c.wave + 1 == c.encounter().battles.len() {
            foe = 21;
        }
        let stage = c.encounter().stage;
        self.stage = STAGES.iter().position(|&s| s == stage).unwrap_or_default();
        let outfit = battle.role(&c.book.atlas.cast).map(|r| usize::from(r.outfit));
        self.series = Series::default();
        self.pick(1, foe);
        if let Some(outfit) = outfit {
            self.outfits[1] = outfit.min(crate::costume_count(&self.root, foe) - 1);
        }
    }
    /// The weapons both bear.
    pub(super) fn mission_arms(&self) -> [usize; 2] {
        let c = &self.campaign;
        let foe = c.encounter().battles.get(c.wave).map_or(0, |b| b.weapon);
        [c.profile.weapon(self.picks[0]), if foe < c.book.weapons[self.picks[1]].len() { foe } else { 0 }]
    }
    pub(super) fn mission_result(&mut self, won: bool, life: i32, remaining: usize) -> bool {
        let c = &mut self.campaign;
        c.remaining = remaining;
        if won && c.wave + 1 < c.encounter().battles.len() {
            if DOUBLED.contains(&c.place()) {
                c.life = life;
                self.leave();
                self.show(View::Wager(0));
                return false;
            }
            self.next_wave(life);
            return true;
        }
        if won {
            let (mut xp, mut gold) = (c.encounter().xp, c.encounter().gold);
            if let (Some(run), Some(d)) = (&mut c.run, &c.book.missions[c.index].dungeon) {
                run.position = run.cursor;
                run.visited |= 1 << run.position;
                run.gold += gold;
                run.xp += xp;
                if run.position != d.boss {
                    c.life = life;
                    c.wave = 0;
                    self.leave();
                    return false;
                }
                xp = run.xp;
                gold = run.gold;
            } else {
                self.succeed();
                return false;
            }
            self.reward(xp, gold);
        } else {
            let held = (c.profile.xp, c.profile.gold);
            // (who lost a wager has nothing)
            let still = if DOUBLED.contains(&c.place()) && c.wave > 0 { 0 } else { CONSOLATION };
            c.profile.fail(still);
            c.outcome = Some(Outcome { lines: vec!["MISSION FAILED"], xp: [held.0, still], gold: [held.1, still] });
        }
        self.conclude(won);
        false
    }
    /// The next of the mission's fights, after one that left `life`.
    fn next_wave(&mut self, life: i32) {
        let c = &mut self.campaign;
        c.wave += 1;
        let battle = c.encounter().battles[c.wave];
        c.life = if battle.hp[0] > 0 { battle.hp[0] } else { (life + battle.recovery).min(LIFE) };
        self.mission_opponent();
    }
    /// The mission is won with what it has given so far.
    fn succeed(&mut self) {
        self.reward(self.campaign.encounter().xp, self.campaign.stake());
        self.conclude(true);
    }
    fn conclude(&mut self, won: bool) {
        let c = &mut self.campaign;
        c.profile.note(c.index, won);
        crate::keep("weapon_master", &c.profile);
        c.index %= PLACES;
        c.run = None;
        c.wave = 0;
        c.world = false;
        self.name = self.announcer.mission(won);
        self.screen = Screen::Master;
        self.show(View::Result(0));
    }
    /// A mission won: what it gives, and the roads it opens.
    fn reward(&mut self, xp: u32, gold: u32) {
        let c = &mut self.campaign;
        let (held, level, chapter, extra) = ((c.profile.xp, c.profile.gold), c.profile.level(), c.chapter(), c.index >= PLACES);
        let open = |c: &Campaign| (0..PLACES).filter(|&id| c.profile.open(id)).collect::<Vec<_>>();
        let (before, tally) = (open(c), c.profile.tally(chapter, extra));
        c.finale = c.index == LAST && !c.profile.done(LAST);
        c.profile.complete(c.index, xp, gold);
        c.profile.restore_prizes(&c.book);
        let mut lines = vec!["MISSION SUCCEEDED!"];
        if c.profile.level() > level {
            lines.push("CLASS UP!");
        }
        let now = c.profile.tally(chapter, extra);
        if now != tally && now[0] == now[1] {
            lines.push("CHAPTER CLEAR!");
        }
        c.outcome = Some(Outcome { lines, xp: [held.0, xp], gold: [held.1, gold] });
        c.news = open(c)
            .into_iter()
            .filter(|id| !before.contains(id))
            .map(|id| {
                let to = master::chapter(id);
                let (what, name) = if to == chapter { ("stage", &c.book.map[16 + id]) } else { ("area", &c.book.map[to]) };
                format!("A road to a new {what}, {{{name}}}, has appeared.")
            })
            .collect();
    }
}
