//! Mode Select, its settings and Character Select as the original lays them out (`docs/soulcalibur2.md`).
use super::{
    board::{flat, tone, Board, MIDDLE, SMALL},
    cinema,
    records::List,
    roster::{self, GRID, RANDOM},
    Mode, Play, Screen, EXTRA, STAGES,
};
use anyhow::Result;
use kumite_sdk::{
    ui::{Color32 as C, Painter},
    Key,
};
use ok_pak_party::{Mode as Party, Play as How};
use serde::{Deserialize, Serialize};

/// Time Attack's courses and Extra Survival's kinds.
const COURSES: [&str; 3] = ["Standard", "Alternative", "Extreme"];
const TRIALS: [&str; 3] = ["Standard", "Death Match", "No Recovery"];
/// The name of a mode's variant; empty where it has but one.
pub(super) fn variant(mode: Mode, variant: usize) -> &'static str {
    match mode {
        Mode::TimeAttack => COURSES[variant % EXTRA],
        Mode::Survival if variant >= EXTRA => TRIALS[variant - EXTRA],
        _ => "",
    }
}
const MENU: usize = 8;
const ROSTER: usize = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Original,
    Extra,
    TimeAttack,
    ExtraTimeAttack,
    ExtraSurvival,
    WeaponMaster,
    Museum,
    Demo,
    Party,
    Options,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Go {
    Open(Page),
    Play(Mode, usize),
    Movie(usize),
    NewGame,
    Settings,
    Records,
    /// OpenKumite's own (`party.rs`).
    Party(How, Party),
}
type Item = (&'static str, &'static str, Go);
const WEAPON_MASTER: [Item; 3] =
    [("Continue", "Continue Weapon Master from where you\nleft off.", Go::Play(Mode::WeaponMaster, 0)), ("New Game", "Start Weapon Master from the beginning.", Go::NewGame), MUSEUM];
const MUSEUM: Item = ("Museum", "View a variety of acquired items.", Go::Open(Page::Museum));
const LEFT: [Item; 6] = [
    ("Original", "Play various modes.", Go::Open(Page::Original)),
    ("Extra", "Play the additional modes.", Go::Open(Page::Extra)),
    ("Weapon Master", "Travel the lands collecting weapons.\n(1-Player)", Go::Open(Page::WeaponMaster)),
    MUSEUM,
    ("4 Players", "Battle with up to four fighters,\nhere or online.", Go::Open(Page::Party)),
    ("Options", "Change various settings.", Go::Open(Page::Options)),
];
impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::TimeAttack => "Time Attack",
            Self::ExtraTimeAttack => "Extra Time Attack",
            Self::ExtraSurvival => "Extra Survival",
            Self::Museum => "Museum",
            Self::Demo => "Demo Theater",
            _ => "",
        }
    }
    /// All that can be there.
    fn all(self) -> &'static [Item] {
        match self {
            Self::Original => &[
                ("Arcade", "Normal Arcade Mode. (1-Player)", Go::Play(Mode::Arcade, 0)),
                ("VS Battle", "Battle other players. (2-Players)", Go::Play(Mode::Versus, 0)),
                ("Time Attack", "Aim for the fastest clear time. (1-Player)", Go::Open(Page::TimeAttack)),
                ("Survival", "Play through 50 stages of 1 round\nbattles. (1-Player)", Go::Play(Mode::Survival, 0)),
                ("Team Battle", "Battle using a team of characters. (1-Player)", Go::Play(Mode::Team, 0)),
                ("VS Team Battle", "Battle using a team of characters. (2-Players)", Go::Play(Mode::VersusTeam, 0)),
                ("Practice", "Practice SOULCALIBUR \x02", Go::Play(Mode::Practice, 0)),
            ],
            Self::TimeAttack => &[
                (COURSES[0], "8-stages, best 2 out of 3 rounds.\n(Difficulty: Normal)", Go::Play(Mode::TimeAttack, 0)),
                (COURSES[1], "8-stages, best 2 out of 3 rounds.\n(Difficulty: Hard)", Go::Play(Mode::TimeAttack, 1)),
                (COURSES[2], "16-stages, 1 round battles.\n(Difficulty: Very Hard)", Go::Play(Mode::TimeAttack, 2)),
            ],
            Self::Extra => &[
                ("Extra Arcade", "Play the Arcade Mode using acquired\nweapons. (1-Player)", Go::Play(Mode::Arcade, EXTRA)),
                ("Extra VS Battle", "Battle other players using acquired\nweapons. (2-Players)", Go::Play(Mode::Versus, EXTRA)),
                ("Extra Time Attack", "Aim for the fastest clear time using acquired\nweapons. (1-Player)", Go::Open(Page::ExtraTimeAttack)),
                ("Extra Survival", "Fight your way through 1 round battles\nwith acquired weapons. (1-Player)", Go::Open(Page::ExtraSurvival)),
                ("Extra Team Battle", "Battle using a team of characters with\nacquired weapons. (1-Player)", Go::Play(Mode::Team, EXTRA)),
                ("Extra VS Team Battle", "Battle using a team of characters with\nacquired weapons. (2-Players)", Go::Play(Mode::VersusTeam, EXTRA)),
                ("Extra Practice", "Practice SOULCALIBUR \x02 using acquired\nweapons.", Go::Play(Mode::Practice, EXTRA)),
            ],
            Self::ExtraTimeAttack => &[
                (COURSES[0], "8-stages, best 2 out of 3 rounds.\n(Difficulty: Normal)", Go::Play(Mode::TimeAttack, EXTRA)),
                (COURSES[1], "8-stages, best 2 out of 3 rounds.\n(Difficulty: Hard)", Go::Play(Mode::TimeAttack, EXTRA + 1)),
                (COURSES[2], "20-stages, 1 round battles.\n(Difficulty: Very Hard)", Go::Play(Mode::TimeAttack, EXTRA + 2)),
            ],
            Self::ExtraSurvival => &[
                (TRIALS[0], "Normal 1 round battles.", Go::Play(Mode::Survival, EXTRA)),
                (TRIALS[1], "1 hit KO battles.", Go::Play(Mode::Survival, EXTRA + 1)),
                (TRIALS[2], "No health recovery.", Go::Play(Mode::Survival, EXTRA + 2)),
            ],
            Self::WeaponMaster => &WEAPON_MASTER,
            Self::Museum => &[("Battle Theater", "Watch two CPU opponents.", Go::Play(Mode::Watch, 0)), ("Demo Theater", "View the opening movies.", Go::Open(Page::Demo))],
            Self::Demo => &[
                ("Weapon Master Opening", "View the Weapon Master Mode opening.", Go::Movie(3)),
                ("Weapon Master Ending", "View the Weapon Master Mode ending.", Go::Movie(4)),
                ("Opening (Home Ver.)", "View the consumer version opening movie.", Go::Movie(0)),
                ("Opening (Arcade Ver.)", "View the arcade version opening movie.", Go::Movie(1)),
                ("Ending (Arcade Ver.)", "View the arcade version ending movie.", Go::Movie(2)),
            ],
            Self::Party => &[
                ("2 vs 2", "Two against two. The computer plays the\nseats nobody takes. (1 to 4 Players)", Go::Party(How::Here, Party::Teams)),
                ("Free for All", "Each against all. The computer plays the\nseats nobody takes. (1 to 4 Players)", Go::Party(How::Here, Party::Free)),
                ("Online", "Battle players at other computers:\n1 vs 1, 2 vs 2 or free for all.", Go::Party(How::Host, Party::Duel)),
            ],
            Self::Options => &[("Game Settings", "Change game settings.", Go::Settings), ("Records", "View game records.", Go::Records)],
        }
    }
}

/// Which of the lists on the right are open, and the choice in each; none: the left list is chosen from.
#[derive(Default)]
pub struct Menu {
    left: usize,
    open: Vec<(Page, usize)>,
    since: usize,
    pub shows: Shows,
}
/// What decides which lines there are: whether there is a game of Weapon Master to go on with, and the Extra modes won.
#[derive(Clone, Default, PartialEq)]
pub struct Shows {
    pub started: bool,
    pub extras: Vec<(Mode, usize)>,
}
impl Shows {
    fn has(&self, go: Go) -> bool {
        match go {
            Go::Play(Mode::WeaponMaster, _) => self.started,
            Go::Play(mode, variant) if variant >= EXTRA => self.extras.contains(&(mode, variant)),
            Go::Open(page @ (Page::Extra | Page::ExtraTimeAttack | Page::ExtraSurvival)) => !self.items(page).is_empty(),
            _ => true,
        }
    }
    fn items(&self, page: Page) -> Vec<Item> {
        // (the Museum has its own place on the left once Extra has)
        let twice = page == Page::WeaponMaster && !self.extras.is_empty();
        page.all().iter().copied().filter(|i| self.has(i.2) && !(twice && i.2 == MUSEUM.2)).collect()
    }
    fn left(&self) -> Vec<Item> {
        LEFT.into_iter().filter(|i| self.has(i.2) && (!self.extras.is_empty() || i.2 != MUSEUM.2)).collect()
    }
}
impl Menu {
    /// The menu with this mode chosen.
    pub fn at(mode: Mode, variant: usize, shows: Shows) -> Self {
        fn find(shows: &Shows, page: Page, wanted: Go) -> Option<Vec<(Page, usize)>> {
            shows.items(page).iter().enumerate().find_map(|(i, item)| match item.2 {
                go if go == wanted => Some(vec![(page, i)]),
                Go::Open(next) => find(shows, next, wanted).map(|way| [vec![(page, i)], way].concat()),
                _ => None,
            })
        }
        // (a new game is asked for where there is none to go on with)
        let wanted = if mode == Mode::WeaponMaster && !shows.started { Go::NewGame } else { Go::Play(mode, variant) };
        let open = |item: &Item| if let Go::Open(page) = item.2 { find(&shows, page, wanted) } else { None };
        let (left, open) = shows.left().iter().enumerate().find_map(|(i, item)| Some((i, open(item)?))).unwrap_or_default();
        Self { left, open, since: 0, shows }
    }
    fn chosen(&self) -> Item {
        self.open.last().map_or_else(|| self.shows.left()[self.left], |&(page, i)| self.shows.items(page)[i])
    }
}

/// Game Settings, by the place in each row's values.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    difficulty: usize,
    rounds: [usize; 2],
    life: usize,
    time: [usize; 2],
    pub stages: bool,
    pub help: bool,
    pub subtitle: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            difficulty: 1,
            rounds: [1; 2],
            life: LIVES.iter().position(|&l| l == 100).unwrap_or(0),
            time: [TIMES.iter().position(|&t| t == 50).unwrap_or(0); 2],
            stages: true,
            help: true,
            subtitle: true,
        }
    }
}
pub(super) const LEVELS: [(&str, &str); 6] = [
    ("EASY", "EASY: For novice players."),
    ("NORMAL", "NORMAL: For intermediate players."),
    ("HARD", "HARD: For advanced intermediate players."),
    ("VERY HARD", "VERY HARD: For advanced players."),
    ("ULTRA HARD", "ULTRA HARD: For expert players."),
    ("EXTREMELY HARD", "EXTREMELY HARD: For master players."),
];
const ROUNDS: usize = 5;
const LIVES: [i32; 5] = [90, 100, 110, 120, 130];
/// In seconds; 0: no limit.
const TIMES: [usize; 8] = [30, 35, 40, 45, 50, 55, 60, 0];
const ROWS: [&str; 11] = [
    "DIFFICULTY LEVEL",
    "FIGHT COUNT <1P GAME>",
    "FIGHT COUNT <VS GAME>",
    "LIFE GAUGE <1P GAME>",
    "ROUND TIME <1P GAME>",
    "ROUND TIME <VS GAME>",
    "STAGE SELECTION",
    "HELP MESSAGES",
    "SUBTITLE",
    "DEFAULT SETTINGS",
    "EXIT",
];
impl Settings {
    pub fn load() -> Self {
        let mut s: Self = super::saved("settings");
        s.difficulty = s.difficulty.min(LEVELS.len() - 1);
        s.life = s.life.min(LIVES.len() - 1);
        s.rounds = s.rounds.map(|r| r.min(ROUNDS - 1));
        s.time = s.time.map(|t| t.min(TIMES.len() - 1));
        s
    }
    /// How hard the CPU plays, 0 to 5; Time Attack's kinds have their own.
    pub fn level(&self, mode: Mode, variant: usize) -> usize {
        if mode == Mode::TimeAttack {
            1 + variant % EXTRA
        } else {
            self.difficulty
        }
    }
    /// The wins, the life of the gauges and the ticks of a round.
    pub fn rules(&self, mode: Mode, variant: usize) -> (u8, i32, usize) {
        let two = usize::from(!mode.single());
        let wins = match mode {
            _ if mode.one_round() => 1,
            Mode::TimeAttack => [2, 2, 1][variant % EXTRA],
            _ => self.rounds[two] as u8 + 1,
        };
        let set = Self::changes(3, mode);
        let life = if set { crate::rules::LIFE * LIVES[self.life] / 100 } else { crate::rules::LIFE };
        (
            wins,
            life,
            match if set || mode.versus() { TIMES[self.time[two]] } else { 50 } {
                0 => usize::MAX,
                t => t * 60,
            },
        )
    }
    fn turn(&mut self, row: usize, on: bool) {
        let step = |v: &mut usize, n: usize| *v = if on { (*v + 1).min(n - 1) } else { v.saturating_sub(1) };
        match row {
            0 => step(&mut self.difficulty, LEVELS.len()),
            1 | 2 => step(&mut self.rounds[row - 1], ROUNDS),
            3 => step(&mut self.life, LIVES.len()),
            4 | 5 => step(&mut self.time[row - 4], TIMES.len()),
            6 => self.stages = !self.stages,
            7 => self.help = !self.help,
            8 => self.subtitle = !self.subtitle,
            _ => {}
        }
    }
    fn value(&self, row: usize) -> String {
        let switch = |on: bool| if on { "ON" } else { "OFF" }.to_owned();
        match row {
            0 => LEVELS[self.difficulty].0.into(),
            1 | 2 => (self.rounds[row - 1] + 1).to_string(),
            3 => format!("{}%", LIVES[self.life]),
            4 | 5 => match TIMES[self.time[row - 4]] {
                0 => "\x04".into(),
                t => t.to_string(),
            },
            6 => switch(self.stages),
            7 => switch(self.help),
            8 => switch(self.subtitle),
            _ => String::new(),
        }
    }
    fn help(&self, row: usize) -> [&'static str; 2] {
        let pick = |on: bool, off: &'static str, yes: &'static str| if on { yes } else { off };
        match row {
            0 => ["Select game difficulty.", LEVELS[self.difficulty].1],
            1 => ["Select number of rounds. (1-Player)", ""],
            2 => ["Select number of rounds. (2-Players)", ""],
            3 => ["Select health amount. (1-Player)", ""],
            4 => ["Select round time. (1-Player)", ""],
            5 => ["Select round time. (2-Players)", ""],
            6 => ["Select stage selection preference.", pick(self.stages, "OFF: Stage selection disabled.", "ON: Stage selection enabled.")],
            7 => ["Select help message preference.", pick(self.help, "OFF: Help messages disabled.", "ON: Help messages enabled.")],
            8 => ["Select subtitle preferences.", pick(self.subtitle, "OFF: Do not display subtitles.", "ON: Display subtitles.")],
            9 => ["Revert to default settings.", ""],
            _ => ["Return to Mode Select.", ""],
        }
    }
    /// The modes a row changes, in `Mode::ALL`'s order.
    fn changes(row: usize, mode: Mode) -> bool {
        match row {
            0 | 3 | 4 => matches!(mode, Mode::Arcade | Mode::Team),
            1 => mode == Mode::Arcade,
            2 => mode == Mode::Versus,
            5 | 6 => mode.versus(),
            8 => !matches!(mode, Mode::Practice | Mode::WeaponMaster),
            10 => false,
            _ => true,
        }
    }
}

pub(super) fn confirms(key: Key) -> bool {
    matches!(key, Key::Start | Key::Button(0 | 2))
}
pub(super) fn backs(key: Key) -> bool {
    matches!(key, Key::Back | Key::Button(1 | 3))
}
pub(super) fn moved(i: usize, n: usize, key: Key) -> usize {
    match key {
        Key::Up => (i + n - 1) % n,
        Key::Down => (i + 1) % n,
        _ => i,
    }
}

impl Play {
    /// Mode Select.
    pub(super) fn mode_key(&mut self, key: Key) {
        let menu = &mut self.menu;
        menu.since = self.tick;
        if let Some((page, i)) = menu.open.last_mut() {
            *i = moved(*i, menu.shows.items(*page).len(), key);
        } else {
            menu.left = moved(menu.left, menu.shows.left().len(), key);
        }
        if backs(key) || key == Key::Left {
            if menu.open.pop().is_none() && backs(key) {
                self.screen = Screen::Title;
            }
            return;
        }
        let go = menu.chosen().2;
        let opens = key == Key::Right && matches!(go, Go::Open(_));
        if !confirms(key) && !opens {
            return;
        }
        match go {
            Go::Open(page) => menu.open.push((page, 0)),
            Go::Play(mode, variant) => {
                self.mode = mode;
                self.variant = variant;
                self.begin_mode();
            }
            Go::Movie(id) => self.cinema = cinema::Player::new(&self.root, cinema::Item::numbered(id)).ok(),
            Go::NewGame => {
                (self.mode, self.variant) = (Mode::WeaponMaster, 0);
                self.master_new();
            }
            Go::Settings => self.screen = Screen::Settings,
            Go::Records => self.screen = Screen::Records,
            Go::Party(play, mode) => self.open_party(play, mode, &[]),
        }
        self.row = 0;
    }
    pub(super) fn settings_key(&mut self, key: Key) {
        self.row = moved(self.row, ROWS.len(), key);
        match key {
            Key::Left | Key::Right => {
                self.settings.turn(self.row, key == Key::Right);
                super::keep("settings", &self.settings);
            }
            _ if backs(key) || (confirms(key) && self.row == ROWS.len() - 1) => self.screen = Screen::Mode,
            _ if confirms(key) && self.row == ROWS.len() - 2 => {
                self.settings = Settings::default();
                super::keep("settings", &self.settings);
            }
            _ => {}
        }
    }
}

/// The clouds behind the menus, across the whole window.
pub(super) fn clouds(b: &mut Board<'_>, tick: usize) -> Result<()> {
    let beyond = b.beyond();
    let (left, right) = (-beyond[0], 640. + beyond[0]);
    b.fill([left, -beyond[1], right, 448. + beyond[1]], C::BLACK);
    let t = tick as f32;
    for (index, wide, speed, alpha) in [(16, 1024., 0.25, 0x80), (17, 512., 0.375, 0x60)] {
        let mut x = left - (left + t * speed).rem_euclid(wide);
        while x < right {
            b.image(MENU, index, [x, 0., x + wide, 448.], [0., 0., wide, 448.], tone(0x80, 0x80, 0x80, alpha))?;
            x += wide;
        }
    }
    Ok(())
}
/// What lies behind a new game's name.
pub(super) fn entry(b: &mut Board<'_>, tick: usize) -> Result<()> {
    clouds(b, tick)?;
    head(b, 0.)
}
/// The bronze head of a menu, mirrored in the middle.
pub(super) fn head(b: &mut Board<'_>, y: f32) -> Result<()> {
    b.image(ROSTER, 3, [0., y, 320., y + 96.], [0., 0., 320., 96.], C::WHITE)?;
    b.image(ROSTER, 3, [320., y, 640., y + 96.], [320., 0., 0., 96.], C::WHITE)
}
pub(super) fn foot(b: &mut Board<'_>, top: f32) {
    let [x, _] = b.beyond();
    b.fill([-x, top, 640. + x, 424.], C::BLACK);
}

/// The light that goes to and fro on the chosen line.
pub(super) fn shine(b: &mut Board<'_>, [x, y, right, bottom]: [f32; 4], time: f32, color: C) {
    let peak = x + (right - x) * (0.5 + 0.5 * (time * 0.0407).sin());
    b.fade([x, y, peak, bottom], true, color);
    b.fade([right, y, peak, bottom], true, color);
}

pub fn mode(game: &mut Play, p: &Painter) -> Result<()> {
    let mut b = Board::new(p, &mut game.art, &game.root);
    clouds(&mut b, game.tick)?;
    b.image(MENU, 1, [-8., 0., 232., 448.], [0., 0., 240., 448.], tone(0x80, 0x80, 0x80, 0x66))?;
    let menu = &game.menu;
    let time = (game.tick - menu.since.min(game.tick)) as f32;
    let grey = tone(0x60, 0x60, 0x60, 0x80);
    let yellow = tone(0x80, 0x80, (64. - 64. * (time * 0.1).cos()) as u8, 0x80);
    let way = tone(0x80, 0x71, 0x46, 0x80);
    for (i, (name, ..)) in menu.shows.left().iter().enumerate() {
        let y = 85. + 40. * i as f32;
        let here = i == menu.left;
        if here && menu.open.is_empty() {
            shine(&mut b, [0., y, 232., y + 32.], time, C::WHITE);
        }
        b.text(
            MIDDLE,
            1,
            [213., y + 4.],
            1.,
            if !here {
                grey
            } else if menu.open.is_empty() {
                yellow
            } else {
                way
            },
            name,
        );
    }
    // While the left list is chosen from, the right one shows what it opens.
    let (page, chosen) = match menu.open.last() {
        Some(&(page, i)) => (page, Some(i)),
        None => match menu.chosen().2 {
            Go::Open(page) => (page, None),
            _ => unreachable!("the left list opens pages"),
        },
    };
    let mut row = 0;
    if !page.title().is_empty() {
        b.text(MIDDLE, -1, [271., 89.], 1., way, page.title());
        row = 1;
    }
    for (i, (name, _, go)) in menu.shows.items(page).iter().enumerate() {
        let (x, y) = (8. * (i + row) as f32, 40. * (i + row) as f32);
        b.light(MENU, 0, [237.9 + x, 86.9 + y, 581.9 + x, 118.9 + y], [0., 0., 344., 32.], C::WHITE)?;
        if chosen == Some(i) {
            shine(&mut b, [238. + x, 85. + y, 582. + x, 117. + y], time, C::WHITE);
        }
        let more = if matches!(go, Go::Open(_)) { " \u{1}" } else { "" };
        b.text(MIDDLE, -1, [271. + x, 89. + y], 1., if chosen == Some(i) { yellow } else { grey }, &format!("{name}{more}"));
    }
    head(&mut b, 0.)?;
    b.text(MIDDLE, 0, [320., 25.], 1., C::WHITE, "MODE SELECT");
    let help = menu.chosen().1;
    foot(&mut b, if help.contains('\n') { 378. } else { 392. });
    b.foot(help, true);
    Ok(())
}

pub fn settings(game: &mut Play, p: &Painter) -> Result<()> {
    let mut b = Board::new(p, &mut game.art, &game.root);
    clouds(&mut b, game.tick)?;
    let [beyond, _] = b.beyond();
    b.window([-beyond - 4., 25., 644. + beyond, 59.]);
    b.text(MIDDLE, -1, [46., 33.], 1., C::WHITE, "Game Settings");
    b.window([17., 89., 419., 347.]);
    b.window([420., 89., 623., 343.]);
    let (s, usual) = (&game.settings, Settings::default());
    let shift = |i: usize| if i < 9 { 0. } else { 38. };
    for (i, row) in ROWS.iter().enumerate() {
        let y = 97. + 19. * i as f32 + shift(i);
        let here = i == game.row;
        if here {
            shine(&mut b, [23., y - 1., 413., y + 19.], game.tick as f32, C::from_rgb(0xc8, 0xcc, 0xd4));
        }
        b.text(SMALL, -1, [21., y], 1., if here { tone(0x80, 0x80, 0, 0x80) } else { tone(0x7c, 0x7c, 0x7c, 0x80) }, row);
        let color = if s.value(i) == usual.value(i) { tone(0, 0x7c, 0, 0x80) } else { C::WHITE };
        b.text(SMALL, 0, [366., y], 1., color, &s.value(i));
        if here && i < 9 {
            for (on, x, arrow) in [(false, 306., "\u{3}"), (true, 403., "\u{1}")] {
                let mut next = s.clone();
                next.turn(i, on);
                if next != *s {
                    b.text(MIDDLE, 0, [x, y - 2.], 1., C::WHITE, arrow);
                }
            }
        }
    }
    let modes = Mode::ALL.into_iter().filter(|&m| m != Mode::Watch).zip(["Arcade", "VS Battle", "Time Attack", "Survival", "Team Battle", "VS Team Battle", "Practice", "Weapon Master"]);
    let extra = modes.clone().filter(|(m, _)| game.menu.shows.extras.iter().any(|e| e.0 == *m)).map(|(m, name)| (m, format!("Extra {name}")));
    for (i, (mode, name)) in modes.map(|(m, name)| (m, name.to_owned())).chain(extra).enumerate() {
        let bright = if Settings::changes(game.row, mode) { 0x80 } else { 0x4c };
        b.text(SMALL, 0, [521.5, 93.5 + 15. * i as f32], 1., tone(bright, bright, bright, 0x80), &name);
    }
    foot(&mut b, 378.);
    let [what, value] = s.help(game.row);
    b.lines([20., 381.], 22., C::WHITE, &format!("{what}\n{value}"));
    b.button(1, [552.5, 402.5]);
    b.text(SMALL, -1, [571., 404.], 1., C::WHITE, "Back");
    Ok(())
}

/// The flames' color of a mode. The original's; VS Battle's is guessed from its VS picture, VS Team Battle's from Team Battle's.
pub(super) fn flames(mode: Mode) -> [u8; 3] {
    match mode {
        Mode::Survival => [0x83, 0x11, 0x86],
        Mode::TimeAttack => [0x33, 0x83, 0x08],
        Mode::Team | Mode::VersusTeam => [0x91, 0x34, 0x09],
        Mode::Versus => [0x86, 0x1a, 0x10],
        Mode::Practice => [0x8a, 0x86, 0x0c],
        _ => [0x0a, 0x6f, 0x92],
    }
}
/// A fighter's first picture in the bank of tiles, one for each costume.
pub(super) fn tile(fighter: usize, costume: usize) -> usize {
    const FIRST: [usize; 24] = [0, 3, 6, 9, 11, 14, 17, 20, 22, 25, 27, 30, 34, 36, 39, 42, 47, 49, 45, 33, 53, 59, 65, 51];
    let first = FIRST[fighter];
    let next = FIRST.iter().copied().filter(|&n| n > first).min().unwrap_or(71);
    if first + costume < next {
        first + costume
    } else {
        first
    }
}
/// The flames' picture at a tick; the right side is ten ahead.
pub(super) fn flame(tick: usize, right: bool) -> usize {
    20 + (tick / 2 + if right { 10 } else { 0 }) % 30
}
/// The picture of a fighter's shape: in the tiles' order, but for Inferno, who has none.
pub(super) fn shape(fighter: usize, costume: usize) -> usize {
    let tile = tile(fighter, costume);
    50 + tile - usize::from(tile >= 33)
}
pub(super) const FRAME: usize = 71;
const MASK: usize = 72;
const QUESTION: usize = 73;
pub(super) const LOCKED: usize = 74;

/// The flames and the coming shapes at the sides of the select screens.
fn sides(b: &mut Board<'_>, lineup: &super::view::Lineup, tick: usize, color: [u8; 3], names: [bool; 2]) -> Result<()> {
    let [beyond, _] = b.beyond();
    let pulse = 0.94 + 0.06 * (tick as f32 * 0.05).sin();
    let [r, g, blue] = color.map(|v| (f32::from(v) * pulse) as u8);
    // The flames stand at the board's sides and go on, mirrored, to the window's.
    let mut sides = Vec::new();
    let mut x = 0.;
    let mut flip = true;
    while x < 256. + beyond {
        sides.push(([256. - x - 256., 256. - x], flip, false));
        sides.push(([384. + x, 640. + x], !flip, true));
        x += 256.;
        flip = !flip;
    }
    let bar = |v: u8, up: u8| v.saturating_add(up);
    b.fade([-beyond, 48., 640. + beyond, 0.], false, flat(bar(r, 0x1c), bar(g, 0x37), bar(blue, 0x2d), 0x60));
    const BANDS: usize = 12;
    for &([x, right], flip, side) in &sides {
        for i in 0..BANDS {
            let at = |i: usize| 173. + (448. - 173.) * i as f32 / BANDS as f32;
            let (top, bottom) = (at(i), at(i + 1));
            let part = (i as f32 + 0.5) / BANDS as f32;
            let [r, g, blue] = [r, g, blue].map(|v| (f32::from(v) * part) as u8);
            let [u, v] = if flip { [128., 0.] } else { [0., 128.] };
            let down = |y: f32| (y - 173.) * 192. / 275.;
            b.light(ROSTER, flame(tick, side), [x, top, right, bottom], [u, down(top), v, down(bottom)], tone(r, g, blue, 0x80))?;
        }
    }
    for seat in 0..2 {
        if let Some((index, white)) = lineup.white(seat, tick) {
            let (place, from) = if seat == 0 { ([0., 0., 224., 448.], [0., 0., 128., 256.]) } else { ([416., 0., 640., 448.], [128., 0., 0., 256.]) };
            b.image(ROSTER, index, place, from, tone(0x80, 0x80, 0x80, (white * 128.) as u8))?;
        }
    }
    for side in (0..2).filter(|&s| names[s]) {
        let (x, right) = if side == 0 { (-beyond, 264.) } else { (376., 640. + beyond) };
        b.fade([x, 370., right, 448.], false, flat(0x26, 0, 0x40, 0x80));
    }
    Ok(())
}
/// The names of the fighters at the foot of the select screens.
fn names(b: &Board<'_>, names: &[String], picks: [usize; 2], random: [bool; 2], shown: [bool; 2]) {
    for seat in (0..2).filter(|&s| shown[s]) {
        let (index, name) = if random[seat] { (usize::MAX, "RANDOM") } else { (picks[seat], names[picks[seat]].as_str()) };
        // (the widest names meet the tiles: they are drawn smaller, as the original's VS screen does)
        let (across, x) = if seat == 0 { (-1, 36.) } else { (1, 604.) };
        b.name(across, [x, 399.25], b.fitting(index, name, 0.75, 170.), index, name);
    }
}

pub fn select(game: &mut Play, p: &Painter) -> Result<()> {
    let tick = game.tick;
    // The opponent's side comes when the first fighter is chosen, or with its player.
    let two = !game.mode.single() && (game.mode.versus() || game.ready[0]) && !game.sizing;
    let team = game.mode.team();
    let color = flames(game.mode);
    let cell_of = |game: &Play, seat: usize| if game.random[seat] { RANDOM } else { game.picks[seat] };
    let cursors = [cell_of(game, 0), cell_of(game, 1)];
    let shown: Vec<bool> = GRID.iter().map(|&f| f == RANDOM || game.selectable(f)).collect();
    let arming = [0, 1].map(|seat| game.arming[seat].then(|| Arming::of(game, seat)));
    let mut b = Board::new(p, &mut game.art, &game.root);
    // (its weapon takes the place of a name)
    let named = [!game.sizing && !game.arming[0], two && !game.arming[1]];
    sides(&mut b, &game.select, tick, color, named)?;
    b.image(ROSTER, 2, [152., 0., 488., 448.], [0., 0., 336., 448.], C::WHITE)?;
    b.image(ROSTER, 1, [0., 0., 16., 448.], [16., 0., 0., 448.], C::WHITE)?;
    b.image(ROSTER, 1, [624., 0., 640., 448.], [0., 0., 16., 448.], C::WHITE)?;
    head(&mut b, 0.)?;
    for (cell, &fighter) in GRID.iter().enumerate() {
        let (c, r) = ((cell % 4) as f32, (cell / 4) as f32);
        let seat = (0..2).rev().find(|&s| (s == 0 && !game.sizing || two) && cursors[s] == fighter);
        let grown = if seat.is_some() { 0. } else { 4.8 };
        let (x, y) = (192. + 64. * c, 50. + 62. * r);
        let (sx, sy) = (204.9 + 58.6 * c, 61.6 + 62. * r);
        b.tile(MASK, [sx, sy, sx + 54.4, sy + 54.4], C::from_black_alpha(130))?;
        let at = [x + grown, y + grown, x + 64. - grown, y + 64. - grown];
        let index = if !shown[cell] {
            LOCKED
        } else if fighter == RANDOM {
            QUESTION
        } else {
            tile(fighter, seat.map_or(0, |s| game.outfits[s]))
        };
        b.tile(index, at, C::WHITE)?;
        if seat.is_some_and(|s| !game.sizing && game.series.teams[s].iter().any(|p| p.fighter == fighter)) {
            b.tile(MASK, at, C::from_black_alpha(120))?;
        }
        b.tile(FRAME, at, C::WHITE)?;
    }
    b.image(ROSTER, 14, [152., 0., 488., 64.], [0., 0., 336., 64.], C::WHITE)?;
    for seat in (0..if game.sizing { 0 } else { 1 + usize::from(two) }).rev() {
        let Some(cell) = GRID.iter().position(|&f| f == cursors[seat]) else { continue };
        let (x, y) = (176. + 64. * (cell % 4) as f32, 36. + 62. * (cell / 4) as f32);
        let glow = if game.ready[seat] { 0x80 } else { (0x70 as f32 + 0x10 as f32 * (tick as f32 * 0.15).sin()) as u8 };
        let index = [5, if game.mode.versus() { 9 } else { 18 }][seat];
        b.image(ROSTER, index, [x, y, x + 96., y + 80.], [0., 0., 96., 80.], tone(glow, glow, glow, 0x80))?;
    }
    b.text(MIDDLE, 0, [320., 25.], 1., C::WHITE, "CHARACTER SELECT");
    let right = two && !game.mode.versus();
    if !game.ready[usize::from(right)] && !game.arming[usize::from(right)] && !game.sizing {
        let x = if right { 408. } else { 0. };
        b.button(0, [27.5 + x, 4.5]);
        b.text(SMALL, -1, [49. + x, 6.], 1., C::WHITE, "CHANGE COSTUME");
    }
    names(&b, &game.names, game.picks, game.random, named);
    for (seat, arming) in arming.iter().enumerate() {
        if let Some(arming) = arming {
            weapon(&mut b, tick, seat, arming)?;
        }
    }
    if !two && !game.mode.versus() {
        let kind = variant(game.mode, game.variant);
        let name = if game.variant >= EXTRA {
            ["Extra\nArcade", "", "Extra\nTime Attack", "Extra\nSurvival", "Extra\nTeam Battle", "", "Extra\nPractice", "", ""]
        } else {
            ["Arcade", "", "Time\nAttack", "Survival", "Team\nBattle", "", "", "Weapon\nMaster", ""]
        }[game.mode as usize];
        let soft = tone(0x80, 0x80, 0x80, 0x6c);
        let lines: Vec<&str> = name.lines().chain((!kind.is_empty()).then_some(kind)).collect();
        for (i, line) in lines.iter().enumerate() {
            b.text(MIDDLE, 0, [523., 130.5 + 40. * i as f32], 1.1, soft, line);
        }
        let best = List::of(game.mode, game.variant).and_then(|list| game.records.best(list, game.picks[0]));
        let best = match game.mode {
            Mode::Survival => best.map(|r| format!("{} WINS", r.count)),
            Mode::Arcade | Mode::Team => None,
            _ => best.map(|r| super::hud::time(r.ticks)),
        };
        if let Some(best) = best {
            b.text(MIDDLE, 0, [523., 146. + 40. * lines.len() as f32], 1., soft, &best);
        }
    }
    if team {
        for seat in 0..if two || game.mode.versus() { 2 } else { 1 } {
            // (the one the cursor is on comes next)
            let next = (!game.sizing && !game.ready[seat] && !game.random[seat]).then_some((game.picks[seat], game.outfits[seat]));
            let team: Vec<usize> = game.series.teams[seat].iter().map(|m| (m.fighter, m.outfit)).chain(next).map(|(f, o)| tile(f, o)).collect();
            slots(&mut b, seat, [game.mode.max_team(), game.team_size], &team, tick)?;
        }
    }
    if game.sizing {
        b.image(ROSTER, 11, [0., 344., 296., 416.], [0., 0., 296., 72.], C::WHITE)?;
        b.text(SMALL, -1, [67., 383.], 1., C::WHITE, "Team size.");
        b.text(MIDDLE, -1, [195., 383.], 1., tone(0x80, 0x80, 0, 0x80), &game.team_size.to_string());
        let pulse = (80. + 48. * (tick as f32 * 0.1).cos()) as u8;
        for (x, arrow, more) in [(182., "\u{3}", game.team_size > 1), (227., "\u{1}", game.team_size < game.mode.max_team())] {
            if more {
                b.text(MIDDLE, 0, [x, 383.], 1., tone(0, pulse, pulse, 0x80), arrow);
            }
        }
    }
    if game.settings.help && tick.saturating_sub(game.entered) < 180 {
        let yellow = tone(0x80, 0x80, 0, 0x80);
        let (color, text) = match (game.sizing, right, game.arming[usize::from(right)]) {
            (true, ..) => (yellow, "Select team size."),
            (_, true, false) => (C::WHITE, "Select opponent."),
            (_, true, true) => (C::WHITE, "Select opponent's\nweapon."),
            (_, false, true) => (yellow, "Select character's\nweapon."),
            _ => (yellow, "Select character."),
        };
        b.window([9., 161., 191., 215.]);
        let top = 179. - 9. * text.matches('\n').count() as f32;
        for (i, line) in text.lines().enumerate() {
            b.text(SMALL, 0, [100., top + 18. * i as f32], 1., color, line);
        }
    }
    if let Some(answer) = game.asks {
        super::pause::ask(&mut b, "Return to the Mode\nSelect Screen?", answer, tick.wrapping_sub(game.since) as f32);
        super::pause::tell(&mut b, if answer == 0 { "Return to the Mode Select Screen." } else { "Close this menu." });
    }
    Ok(())
}

/// A seat's choice of a weapon: its name, what is said of it, and the places of those there are.
struct Arming {
    name: String,
    about: String,
    dots: Vec<(usize, bool)>,
}
impl Arming {
    fn of(game: &Play, seat: usize) -> Self {
        let (fighter, item) = (game.picks[seat], game.arms[seat]);
        let (book, held) = (&game.campaign.book, game.held(fighter));
        let text = |list: &[Vec<String>]| list.get(fighter).and_then(|l| l.get(item)).cloned().unwrap_or_default();
        let dots = game.campaign.arms(fighter).into_iter().enumerate().filter(|(_, other)| held.contains(other)).map(|(i, other)| (i, other == item)).collect();
        Self { name: text(&book.weapons), about: text(&book.about), dots }
    }
}
/// What is said of the weapon a seat is choosing, its name, and its place among those there are.
fn weapon(b: &mut Board<'_>, tick: usize, seat: usize, arming: &Arming) -> Result<()> {
    // (the opponent's side, mirrored)
    let x = if seat == 0 { 0. } else { 440. };
    b.window([9. + x, 261., 191. + x, 343.]);
    for (i, line) in arming.about.lines().enumerate() {
        b.text(SMALL, -1, [14. + x, 267. + 18. * i as f32], 1., C::WHITE, line);
    }
    let left = if seat == 0 { 0. } else { 344. };
    b.image(ROSTER, [19, 10][seat], [left, 344., left + 296., 416.], [0., 0., 296., 72.], C::WHITE)?;
    for &(i, here) in &arming.dots {
        let x = if seat == 0 { 35. } else { 476. } + 12. * i as f32;
        b.image(ROSTER, if here { DOTS[1] } else { DOTS[0] }, [x, 348., x + 8., 356.], [0., 0., 8., 8.], C::WHITE)?;
        if here {
            b.light(ROSTER, 13, [x - 12., 336., x + 20., 368.], [0., 0., 32., 32.], tone(0x71, 0x71, 0x71, 0x80))?;
        }
    }
    let middle = if seat == 0 { 156. } else { 484. };
    b.text(SMALL, 0, [middle, 377.], 1., C::WHITE, &arming.name);
    if arming.dots.len() > 1 {
        let pulse = (80. + 48. * (tick as f32 * 0.1).cos()) as u8;
        for (off, arrow) in [(-118., "\u{3}"), (118., "\u{1}")] {
            b.text(MIDDLE, 0, [middle + off, 373.], 1., tone(0, pulse, pulse, 0x80), arrow);
        }
    }
    Ok(())
}
/// The dots of the weapons there are, and of the chosen one.
const DOTS: [usize; 2] = [17, 12];

/// The places of a team, `size` of `most`: numbered, or with their fighters' portraits.
fn slots(b: &mut Board<'_>, seat: usize, [most, size]: [usize; 2], team: &[usize], tick: usize) -> Result<()> {
    let at = |i: usize| ([28., 476.][seat] + 72. * (i % 2) as f32, 78. + 72. * (i / 2) as f32);
    let glow = (0x7b as f32 + 4. * (tick as f32 * 0.1).sin()) as u8;
    for (x, y) in (0..most).map(at) {
        b.light(ROSTER, 4, [x - 32., y - 32., x + 96., y + 96.], [0., 0., 128., 128.], tone(glow, glow, glow, 0x80))?;
    }
    for i in 0..size {
        let (x, y) = at(i);
        b.image(ROSTER, 0, [x, y, x + 64., y + 64.], [0., 0., 64., 64.], C::WHITE)?;
        match team.get(i) {
            Some(&portrait) => b.tile(portrait, [x + 6., y + 6., x + 58., y + 58.], C::WHITE)?,
            None => b.text(MIDDLE, 0, [x + 32., y + 21.], 1., C::WHITE, &(i + 1).to_string()),
        }
    }
    Ok(())
}

/// The arenas of the reel in the original's order (`0x3fe310`): their pictures in the select screen's record and their own
/// records, one for each of their looks. First "?"; the last five have to be won.
pub(super) const REEL: [&[(usize, usize)]; 16] = [
    &[(147, usize::MAX)],
    &[(121, 20)],
    &[(125, 76)],
    &[(123, 48)],
    &[(128, 118)],
    &[(127, 104)],
    &[(129, 132)],
    &[(130, 146)],
    &[(126, 90)],
    &[(124, 62)],
    &[(122, 34)],
    &[(131, 174), (134, 181)],
    &[(132, 194), (135, 201)],
    &[(136, 221), (133, 214), (138, 228), (139, 235)],
    &[(141, 295), (143, 302), (140, 288)],
    &[(142, 377), (144, 384), (137, 335)],
];
/// How many of them are always there.
const OPEN: usize = 11;
/// One of the arenas that need not be won.
pub(super) fn any_arena(n: usize) -> usize {
    REEL[1 + n % (OPEN - 1)][0].1
}
/// The ticks the reel moves on.
const ROLL: usize = 8;
pub fn arenas(game: &mut Play, p: &Painter) -> Result<()> {
    let tick = game.tick;
    let shown: [bool; REEL.len()] = std::array::from_fn(|i| game.on_reel(i));
    let mut b = Board::new(p, &mut game.art, &game.root);
    let reel: Vec<usize> = (0..REEL.len()).filter(|&i| shown[i]).collect();
    let here = reel.iter().position(|&i| i == game.spot).unwrap_or(0);
    sides(&mut b, &game.select, tick, flames(game.mode), [true; 2])?;
    b.image(ROSTER, 2, [152., 0., 488., 448.], [0., 0., 336., 448.], C::WHITE)?;
    b.image(ROSTER, 1, [0., 0., 16., 448.], [16., 0., 0., 448.], C::WHITE)?;
    b.image(ROSTER, 1, [624., 0., 640., 448.], [0., 0., 16., 448.], C::WHITE)?;
    b.fade([220., 0., 235., 448.], true, C::BLACK);
    b.fade([420., 0., 405., 448.], true, C::BLACK);
    b.fill([235., 0., 405., 448.], C::BLACK);
    let (down, since) = game.rolled;
    let left = 1. - (tick.saturating_sub(since) as f32 / ROLL as f32).min(1.);
    let off = 132. * left * if down { 1. } else { -1. };
    for i in -2..=2_isize {
        let y = 168. + 132. * i as f32 + off;
        let index = reel[(here as isize + i).rem_euclid(reel.len() as isize) as usize];
        let look = if i == 0 { game.look } else { 0 };
        // The chosen one is bright, those beside it dim and bluish.
        let near = 1. - ((y - 168.) / 132.).abs().min(1.);
        let mix = |from: f32| (from + (135. - from) * near) as u8;
        b.image(ROSTER, REEL[index][look].0, [248., y, 392., y + 112.], [0., 0., 144., 112.], tone(mix(92.), mix(88.), mix(110.), 0x80))?;
    }
    head(&mut b, 0.)?;
    b.image(ROSTER, 14, [152., 0., 488., 64.], [0., 0., 336., 64.], C::WHITE)?;
    let glow = (0x90 as f32 + 0x10 as f32 * (tick as f32 * 0.15).sin()) as u8;
    let glow = tone(glow, glow, glow, 0x80);
    for (at, from) in [
        ([393., 171., 400., 278.], [74., 38., 80., 46.]),
        ([239., 171., 246., 278.], [16., 33., 22., 41.]),
        ([247., 281., 392., 286.], [26., 74., 34., 78.]),
        ([269.5, 162., 391.5, 167.], [56., 14., 64., 18.]),
        ([390.5, 276.5, 400.5, 286.5], [71., 69., 80., 78.]),
        ([237.5, 276.5, 247.5, 286.5], [16., 69., 25., 78.]),
        ([390.5, 160.5, 400.5, 170.5], [71., 14., 80., 23.]),
        ([232., 149., 271., 172.], [10., 1., 48., 23.]),
    ] {
        b.image(ROSTER, 5, at, from, glow)?;
    }
    // The arrows run outward and go out.
    for i in 0..3 {
        let t = ((tick % 24) as f32 / 24. + i as f32) / 3.;
        let color = tone(0x80, 0x13, 0x26, (0x50 as f32 * (1. - t)) as u8);
        b.cell(MIDDLE, [309.5, 143. - 24. * t], 1., color, 0x1c);
        b.cell(MIDDLE, [309.5, 281. + 24. * t], 1., color, 0x16);
        if REEL[game.spot].len() > 1 {
            b.cell(MIDDLE, [221. - 24. * t, 211.], 1., color, 0x18);
            b.cell(MIDDLE, [398. + 24. * t, 211.], 1., color, 0x1a);
        }
    }
    b.text(MIDDLE, 0, [320., 25.], 1., C::WHITE, "STAGE SELECT");
    names(&b, &game.names, game.picks, [false; 2], [true; 2]);
    if tick % 60 < 40 {
        for (x, y, line) in [(36., 257., "SELECT A"), (57., 289., "STAGE")] {
            b.text(MIDDLE, -1, [x + 2., y + 3.], 1., C::BLACK, line);
            b.text(MIDDLE, -1, [x, y], 1., C::WHITE, line);
        }
    }
    Ok(())
}
/// The VS screen's picture of a mode.
pub(super) fn meeting(mode: Mode, cleared: u32) -> usize {
    match mode {
        Mode::Arcade if cleared == 7 => 46,
        Mode::TimeAttack => 41,
        Mode::Survival => 42,
        Mode::Team | Mode::VersusTeam => 43,
        Mode::Practice => 44,
        Mode::Versus => 45,
        _ => 39,
    }
}
pub(super) fn title(mode: Mode, variant: usize) -> String {
    let name = match mode {
        Mode::Versus => "VS BATTLE",
        mode => mode.label(),
    };
    format!("{}{name}", if variant >= EXTRA { "EXTRA " } else { "" })
}
pub fn versus(game: &mut Play, p: &Painter) -> Result<()> {
    let mut b = Board::new(p, &mut game.art, &game.root);
    for (from, to) in [(320., 640.), (320., 0.)] {
        b.fade([from, 376., to, 412.], true, flat(0, 0x10, 0, 0x48));
    }
    b.fill([120., 414., 520., 448.], C::BLACK);
    b.text(MIDDLE, 0, [320., 37.], 1., C::WHITE, &title(game.mode, game.variant));
    let kind = variant(game.mode, game.variant).to_uppercase();
    let stage = game.series.cleared + 1;
    let line = match game.mode {
        Mode::Arcade if stage == 8 => "FINAL STAGE".into(),
        Mode::Survival if !kind.is_empty() => kind,
        Mode::Arcade | Mode::Survival => format!("STAGE {stage}"),
        Mode::TimeAttack => format!("{kind} STAGE {stage}"),
        _ => String::new(),
    };
    b.text(MIDDLE, 0, [320., 67.], 1., C::WHITE, &line);
    for (seat, &fighter) in game.picks.iter().enumerate() {
        let name = &game.names[fighter];
        let (across, x) = [(-1, 21.), (1, 619.)][seat];
        b.name(across, [x, 378.25], b.fitting(fighter, name, 0.649, 230.), fighter, name);
    }
    let pulse = (0x68 as f32 + 0x18 as f32 * (game.tick as f32 * 0.08).sin()) as u8;
    b.text(SMALL, 0, [320., 420.], 1., tone(pulse, pulse, pulse, 0x80), "SOULCALIBUR \u{2}");
    Ok(())
}

impl Play {
    /// Whether the reel has this one: those to be won are only in the Extra modes.
    pub(super) fn on_reel(&self, i: usize) -> bool {
        i < OPEN || self.mode == Mode::Watch || self.variant >= EXTRA && self.arena_open(i - OPEN)
    }
    /// The reel of arenas, one on.
    pub(super) fn roll(&mut self, down: bool) {
        loop {
            self.spot = (self.spot + if down { 1 } else { REEL.len() - 1 }) % REEL.len();
            if self.on_reel(self.spot) {
                break;
            }
        }
        (self.look, self.rolled) = (0, (down, self.tick));
    }
    /// Another look of the same arena.
    pub(super) fn turn(&mut self, on: bool) {
        let looks = REEL[self.spot].len();
        self.look = (self.look + if on { 1 } else { looks - 1 }) % looks;
    }
    /// The arena of the reel's picture; "?" is any.
    pub(super) fn arena(&mut self) {
        let open: Vec<usize> = (1..REEL.len()).filter(|&i| self.on_reel(i)).collect();
        let (_, id) = if self.spot == 0 { REEL[open[self.tick.wrapping_mul(2_654_435_761) / 7 % open.len()]][0] } else { REEL[self.spot][self.look] };
        self.stage = STAGES.iter().position(|&s| s == id).unwrap_or_default();
    }
    /// The next weapon of those a seat's fighter has.
    pub(super) fn rearm(&mut self, seat: usize, key: Key) {
        let held = self.held(self.picks[seat]);
        let at = held.iter().position(|&item| item == self.arms[seat]).unwrap_or(0);
        match key {
            Key::Left => self.arms[seat] = held[(at + held.len() - 1) % held.len()],
            Key::Right => self.arms[seat] = held[(at + 1) % held.len()],
            _ => {}
        }
    }
    /// The cursor of a seat, one key on.
    pub(super) fn point(&mut self, seat: usize, key: Key) {
        let from = if self.random[seat] { RANDOM } else { self.picks[seat] };
        let to = roster::navigate(from, key, |n| self.selectable(n));
        self.random[seat] = to == RANDOM;
        if to != RANDOM {
            self.pick(seat, to);
        }
    }
    /// "?" becomes a fighter.
    pub(super) fn draw_lot(&mut self, seat: usize) {
        if !std::mem::take(&mut self.random[seat]) {
            return;
        }
        let team = &self.series.teams[seat];
        let open: Vec<usize> = GRID.iter().copied().filter(|&f| f != RANDOM && self.selectable(f) && team.iter().all(|p| p.fighter != f)).collect();
        if let Some(&fighter) = open.get(self.tick.wrapping_mul(2_654_435_761) / 7 % open.len().max(1)) {
            self.pick(seat, fighter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_mode_is_in_the_menu_and_opens_where_it_is() {
        let extras = [(Mode::Arcade, 3), (Mode::TimeAttack, 3), (Mode::TimeAttack, 5), (Mode::Survival, 4), (Mode::Practice, 3)];
        for shows in [Shows { started: true, extras: vec![] }, Shows { started: true, extras: extras.to_vec() }] {
            let more = shows.extras.clone();
            for (mode, variant) in Mode::ALL.map(|m| (m, 0)).into_iter().chain([(Mode::TimeAttack, 1), (Mode::TimeAttack, 2)]).chain(more) {
                assert_eq!(Menu::at(mode, variant, shows.clone()).chosen().2, Go::Play(mode, variant));
            }
            assert_eq!(shows.left().len(), if shows.extras.is_empty() { 4 } else { 6 });
            // (only what was won is there)
            assert_eq!(shows.items(Page::Extra).len(), if shows.extras.is_empty() { 0 } else { 4 });
        }
        assert_eq!(Menu::at(Mode::WeaponMaster, 0, Shows::default()).chosen().2, Go::NewGame);
    }
    #[test]
    fn settings_reach_the_rules() {
        let mut s = Settings::default();
        assert_eq!(s.rules(Mode::Arcade, 0), (2, 240, 3000));
        assert_eq!(s.rules(Mode::TimeAttack, 2).0, 1);
        assert_eq!(s.level(Mode::TimeAttack, 1), 2);
        s.rounds = [4, 0];
        s.life = 0;
        s.time[1] = TIMES.len() - 1;
        assert_eq!(s.rules(Mode::Arcade, 0), (5, 216, 3000));
        assert_eq!(s.rules(Mode::Versus, 0), (1, 240, usize::MAX));
        assert_eq!(s.rules(Mode::Survival, 0), (1, 240, 3000));
    }
    #[test]
    fn each_costume_has_its_tile_or_the_first() {
        assert!(REEL[1..].iter().flat_map(|r| r.iter()).all(|r| STAGES.contains(&r.1)));
        assert_eq!([tile(0, 2), tile(0, 3), tile(3, 1), tile(3, 2), tile(22, 5), tile(22, 6)], [2, 0, 10, 9, 70, 65]);
    }
}
