//! Soulcalibur II as a game pak: menus, modes, cinematics, matches and their picture. The match's rules are
//! `crate::rules`; the disc's data is the pak's `assets`.
mod atlas;
mod board;
mod cinema;
mod cloth;
mod correctives;
pub mod effects;
mod entry;
mod expression;
pub mod gpu;
mod hair;
mod hud;
mod light;
mod lining;
mod master;
mod menu;
mod naming;
mod party;
mod pause;
mod performance;
mod practice;
mod records;
mod replay;
mod result;
pub mod roster;
pub mod rules;
mod scenery;
pub mod soundtrack;
mod tale;
mod trail;
mod unlocks;
pub mod view;
mod voices;
use crate::rules::{
    data,
    route::{Extra, Route, EXTRA},
    series::{Mode, Pick, Series},
    Fight, STAGES,
};
use anyhow::{Context, Result};
use gpu::Sdk;
use kumite_sdk::ui::{vec2, Align2, Color32, FontId, Painter};
use kumite_sdk::{
    button,
    versus::{Kind, Rollback, Versus},
    Input, Key,
};
use ok_pak_common::input::Pad;
use ok_soulcalibur2_converter::{fighter_slot, FIGHTER_IDS};
use performance::{Cut, Shot, NUMBER};
use records::{List, Run};
use std::path::{Path, PathBuf};

const ROOT: &str = "assets";
/// Interleaved stereo at 48 kHz.
type Clip = std::sync::Arc<[f32]>;

pub(crate) fn touch() -> bool {
    kumite_sdk::preferences().touch
}
pub(crate) fn saved<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    kumite_sdk::saved(name).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub(crate) fn keep(name: &str, value: &impl serde::Serialize) {
    if let Ok(b) = serde_json::to_vec(value) {
        kumite_sdk::save(name, &b);
    }
}
fn pad(bits: u16) -> Pad {
    let on = |b| bits & b != 0;
    Pad { up: on(button::UP), down: on(button::DOWN), left: on(button::LEFT), right: on(button::RIGHT), buttons: (bits & 15) as u8, start: on(button::START) }
}
fn bits(p: Pad) -> u16 {
    let flags = [p.up, p.down, p.left, p.right, p.start];
    flags.iter().enumerate().fold(u16::from(p.buttons & 15), |bits, (i, on)| bits | u16::from(*on) << (4 + i))
}

/// A match as both players must see it.
#[derive(Clone)]
struct Bout(Fight);
impl Rollback for Bout {
    fn hash(&self) -> u64 {
        self.0.checksum(0)
    }
    fn play(&mut self, pads: [u16; 2]) {
        self.0.step(pads.map(pad));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Title,
    Mode,
    Settings,
    Records,
    Master,
    Roster,
    Arena,
    /// Both fighters face to face before a match.
    Meeting,
    Fight,
}

struct Play {
    polished: bool,
    root: PathBuf,
    names: Vec<String>,
    screen: Screen,
    mode: Mode,
    /// Which of Time Attack's courses or Survival's kinds; from `EXTRA` on, those of the Extra modes.
    variant: usize,
    /// None: the pack has not got them.
    extra: Option<std::sync::Arc<Extra>>,
    /// What was won is told before anything else.
    notices: Option<unlocks::Notices>,
    menu: menu::Menu,
    settings: menu::Settings,
    /// The row chosen on a page of the menu.
    row: usize,
    /// The first line seen of a list of records.
    top: usize,
    /// The tick the select screen opened at.
    entered: usize,
    /// The cursor is on "?".
    random: [bool; 2],
    /// The command line named the arena.
    fixed_stage: bool,
    campaign: master::Campaign,
    cpu_level: usize,
    picks: [usize; 2],
    unlock_all: bool,
    skip_intro: bool,
    outfits: [usize; 2],
    p2_outfit_selected: bool,
    /// The seats choosing a weapon for their fighter, and the weapons.
    arming: [bool; 2],
    arms: [usize; 2],
    ready: [bool; 2],
    stage: usize,
    fight: Option<Fight>,
    versus: Option<Versus<Bout>>,
    replay: replay::Replay,
    training: practice::Training,
    scene: Option<view::Scene>,
    cut: Option<Cut>,
    /// The ticks a decided match has waited for a player.
    waited: usize,
    select: view::Lineup,
    /// The place on the reel of arenas and the look of the one there; whether it moved down last, and when.
    spot: usize,
    look: usize,
    rolled: (bool, usize),
    art: hud::Art,
    /// The window START opened in a fight, and when something in it was last chosen.
    pause: Option<pause::Pause>,
    since: usize,
    tick: usize,
    series: Series,
    team_size: usize,
    /// Character Select first asks for the size of the teams.
    sizing: bool,
    /// Its question whether to leave: the answer chosen.
    asks: Option<usize>,
    new_record: bool,
    /// The name of a new record, once its run has ended.
    entry: Option<entry::Entry>,
    records: records::Records,
    announcer: voices::Announcer,
    sounds: [Option<Clip>; 8],
    voices: [voices::Bank; 2],
    name: Option<Clip>,
    cue: Option<usize>,
    cinema: Option<Box<cinema::Player>>,
    track: soundtrack::Background,
    demo: Option<Demo>,
    /// Of four, or online: it has its own screens.
    party: Option<Box<party::Party>>,
}
// The first eight slots are full-detail costumes. The next eight contain
// their low-detail counterparts, which do not belong in the picker.
pub fn costume_count(root: &Path, fighter: usize) -> usize {
    let base = ok_soulcalibur2_converter::fighter_slot(fighter);
    (1..8).find(|i| !kumite_fs::exists(&root.join(format!("olk/4-{}.bin", base + i)))).unwrap_or(8)
}

fn default_outfit(mode: Mode, picks: [usize; 2], seat: usize, count: usize) -> usize {
    // A CPU rival and the Practice dummy use their primary model. Keep
    // the second colour for a mirror and for two-controller selection.
    if mode.versus() || picks[0] == picks[1] {
        seat.min(count.saturating_sub(1))
    } else {
        0
    }
}

/// The CPU's profile of each level's name. (Provisional.)
const PROFILES: [usize; 6] = [2, 4, 5, 6, 7, 9];

impl Play {
    fn new(root: &Path, args: &[String]) -> Result<Self> {
        let names = data::roster(root)?;
        let opt = |key: &str| args.windows(2).find(|p| p[0] == key).map(|p| p[1].as_str());
        let mut picks = [0, 2];
        for (i, key) in ["--p1", "--p2"].into_iter().enumerate() {
            if let Some(name) = opt(key) {
                picks[i] = names.iter().position(|s| s.eq_ignore_ascii_case(name)).context("unknown Soulcalibur II fighter")?;
            }
        }
        let stage = if let Some(v) = opt("--arena") {
            let id = v.parse::<usize>()?;
            STAGES.iter().position(|s| *s == id).context("unknown stage record")?
        } else {
            0
        };
        let flag = |k: &str| args.iter().any(|s| s == k);
        let unlock_all = kumite_sdk::preferences().unlock_all;
        let screen = if flag("--modes") {
            Screen::Mode
        } else if flag("--select") {
            Screen::Roster
        } else if flag("--stages") {
            Screen::Arena
        } else if flag("--fight") {
            Screen::Fight
        } else {
            Screen::Title
        };
        let mode = if flag("--weapon-master") {
            Mode::WeaponMaster
        } else if flag("--vs-team") {
            Mode::VersusTeam
        } else if flag("--team-battle") {
            Mode::Team
        } else if flag("--time-attack") {
            Mode::TimeAttack
        } else if flag("--survival") {
            Mode::Survival
        } else if flag("--vs") {
            Mode::Versus
        } else if flag("--practice") {
            Mode::Practice
        } else if flag("--watch") {
            Mode::Watch
        } else {
            Mode::Arcade
        };
        let mut outfits = [0; 2];
        for (seat, flag) in ["--p1-costume", "--p2-costume"].iter().enumerate() {
            let count = costume_count(root, picks[seat]);
            let selected = opt(flag).map(str::parse::<usize>).transpose()?.unwrap_or_else(|| 1 + default_outfit(mode, picks, seat, count));
            anyhow::ensure!((1..=count).contains(&selected), "expected costume 1 to {count} for {}", names[picks[seat]]);
            outfits[seat] = selected - 1;
        }
        let cpu_level = opt("--cpu-level").map(str::parse::<usize>).transpose()?;
        anyhow::ensure!(cpu_level.is_none_or(|level| (1..=10).contains(&level)), "--cpu-level expects 1 to 10");
        let team_size = opt("--team-size").map(str::parse::<usize>).transpose()?.unwrap_or(3);
        anyhow::ensure!((1..=mode.max_team()).contains(&team_size), "invalid team size");
        let variant = opt("--variant").map(str::parse::<usize>).transpose()?.unwrap_or(0);
        let campaign = master::Campaign::new(root)?;
        let mut game = Self {
            root: root.to_owned(),
            polished: opt("--look") != Some("original"),
            records: records::Records::load(),
            names,
            screen,
            mode,
            variant,
            extra: Extra::load(root),
            notices: None,
            menu: menu::Menu::default(),
            settings: menu::Settings::load(),
            row: 0,
            top: 0,
            entered: 0,
            random: [false; 2],
            fixed_stage: opt("--arena").is_some(),
            cpu_level: cpu_level.unwrap_or_default(),
            picks,
            unlock_all,
            campaign,
            skip_intro: flag("--no-intro"),
            outfits,
            p2_outfit_selected: opt("--p2-costume").is_some(),
            arming: [false; 2],
            arms: [0; 2],
            ready: [false; 2],
            stage,
            fight: None,
            versus: None,
            replay: Default::default(),
            training: Default::default(),
            scene: None,
            cut: None,
            waited: 0,
            select: view::Lineup::default(),
            spot: 1,
            look: 0,
            rolled: (false, 0),
            art: hud::Art::default(),
            pause: None,
            since: 0,
            tick: 0,
            team_size,
            sizing: false,
            asks: None,
            series: Series::default(),
            new_record: false,
            entry: None,
            announcer: voices::Announcer::load(root),
            sounds: voices::effects(root),
            voices: Default::default(),
            name: None,
            cue: None,
            cinema: None,
            track: Default::default(),
            demo: None,
            party: None,
        };
        let known = match mode {
            Mode::TimeAttack => variant < 2 * EXTRA,
            Mode::Survival => variant == 0 || (EXTRA..2 * EXTRA).contains(&variant),
            Mode::Watch | Mode::WeaponMaster => variant == 0,
            _ => variant == 0 || variant == EXTRA,
        };
        anyhow::ensure!(known && (variant < EXTRA || game.extra.is_some()), "unknown --variant");
        game.menu = menu::Menu::at(mode, variant, game.shows());
        if let Some(item) = opt("--movie").map(|v| v.parse::<usize>()).transpose()?.map(cinema::Item::numbered).or_else(|| flag("--ending").then_some(cinema::Item::Story(picks[0]))) {
            game.screen = Screen::Title;
            game.cinema = Some(cinema::Player::new(root, item)?);
        }
        if game.screen == Screen::Roster {
            game.roster();
        }
        if mode == Mode::WeaponMaster {
            if let Some(id) = opt("--mission") {
                let number = id.parse::<usize>()?;
                anyhow::ensure!(number > 0 && game.campaign.profile.open(number - 1), "mission is locked or out of range");
                game.campaign.index = number - 1;
            }
            if !game.available(game.picks[0]) {
                game.pick(0, 0);
            }
            if flag("--fight") {
                game.campaign.begin();
                if game.campaign.run.is_some() {
                    game.screen = Screen::Master;
                } else {
                    game.mission_opponent();
                }
            } else if !flag("--modes") {
                if flag("--select") {
                    game.campaign.profile.hero = None;
                } else {
                    game.campaign.profile.hero.get_or_insert((game.picks[0] as u8, game.outfits[0] as u8));
                }
                game.master_home();
            }
        }
        if opt("--frames").is_some() {
            // a picture for the documents: straight into the fight, unless it is of another screen
            game.skip_intro |= !flag("--intro");
            let other = ["--modes", "--select", "--title", "--stages", "--map"].into_iter().any(flag);
            if game.cinema.is_none() && game.campaign.run.is_none() && !other {
                if mode == Mode::WeaponMaster && game.screen != Screen::Fight {
                    anyhow::ensure!(game.campaign.book.missions[game.campaign.index].dungeon.is_none(), "use --fight to enter a dungeon or --map for the campaign");
                    game.mission_opponent();
                }
                game.screen = Screen::Fight;
            }
            game.demo = Some(Demo::new(args)?);
        }
        if mode == Mode::Versus && game.cinema.is_none() {
            let key = fingerprint(&game)?;
            game.versus = Versus::open(&format!("{key:016x}")).map_err(anyhow::Error::msg)?;
        }
        if game.live() {
            game.screen = Screen::Fight;
            game.skip_intro = true;
        }
        game.party_args(args)?;
        Ok(game)
    }
    /// Who fights next. A series begins with it, but for a next bout.
    fn line_up(&mut self) -> Result<()> {
        if self.series.teams[0].is_empty() || !matches!(self.screen, Screen::Fight | Screen::Meeting) {
            let picks = std::array::from_fn(|i| Pick { fighter: self.picks[i], outfit: self.outfits[i], arms: self.arms[i] });
            let route = self.mode.single().then(|| self.route(picks[0].fighter));
            self.series.begin(self.mode, route, picks, self.names.len(), self.team_size);
            self.new_record = false;
        }
        for (seat, pick) in self.series.entrants().context("missing team member")?.into_iter().enumerate() {
            self.picks[seat] = pick.fighter;
            self.outfits[seat] = pick.outfit;
            self.arms[seat] = pick.arms;
        }
        Ok(())
    }
    fn route(&self, hero: usize) -> Route {
        let route = Route::new(self.mode, self.variant, FIGHTER_IDS[hero], kumite_sdk::now());
        match self.holdings() {
            Some((extra, held)) => route.extra(extra, held),
            None => route,
        }
    }
    /// The next bout, by the VS screen when its fighters are new.
    fn meet(&mut self) -> Result<()> {
        let chosen = self.screen == Screen::Roster;
        self.line_up()?;
        if self.skip_intro || self.mode == Mode::WeaponMaster || self.series.current != [0, 0] || (self.mode == Mode::Survival && self.series.cleared > 0) {
            return self.start(&Sdk::default());
        }
        self.fight = None;
        self.scene = None;
        self.cut = None;
        self.screen = Screen::Meeting;
        // The chosen fighter comes near first.
        self.entered = self.tick + if chosen { CHOSEN } else { 0 };
        Ok(())
    }
    fn start_bout(&mut self) -> Result<Fight> {
        self.line_up()?;
        let weapons = if self.mode == Mode::WeaponMaster { self.mission_arms() } else { self.arms };
        let mut fight = Fight::equipped(&self.root, self.picks, STAGES[self.stage], weapons)?;
        fight.sudden = self.mode == Mode::Survival && self.variant == EXTRA + 1;
        fight.training = self.mode == Mode::Practice;
        if !fight.training {
            (fight.call, fight.opening) = (true, rules::CALL);
        }
        if fight.training {
            self.training = practice::Training::new(self.training.setup);
        }
        // (two apart have the same rules whatever each has chosen)
        let chosen = if self.live() { &menu::Settings::default() } else { &self.settings };
        let level = PROFILES[if fight.training { self.training.setup.level } else { chosen.level(self.mode, self.variant) }];
        fight.cpu_profile(self.cpu_level.checked_sub(1).unwrap_or(level + self.series.cleared.min(5) as usize));
        if !self.live() {
            fight.chance((kumite_sdk::random() >> 32) as u32);
        }
        if self.mode != Mode::WeaponMaster {
            (fight.target_wins, fight.life, fight.limit) = chosen.rules(self.mode, self.variant);
        }
        for (actor, life) in fight.actors.iter_mut().zip(self.series.life) {
            actor.life = life * fight.life / rules::LIFE;
        }
        if self.mode == Mode::WeaponMaster {
            self.campaign.configure(&mut fight, self.cpu_level == 0);
        }
        if fight.target_wins == 1 && !fight.training {
            fight.brought = Some(fight.actors.each_ref().map(|a| a.life));
        }
        Ok(fight)
    }
    fn start(&mut self, r: &Sdk) -> Result<()> {
        let fight = self.start_bout()?;
        let arena = view::Preview::load(&self.root, r, STAGES[self.stage], self.polished)?;
        let scene = view::Scene::load(&self.root, r, arena, &fight.actors, &self.outfits)?;
        // Play the full entrance for fresh lineups, keeping rapid
        // replacement bouts and Survival streaks moving.
        self.cut = if self.skip_intro || self.series.current != [0, 0] || (self.mode == Mode::Survival && self.series.cleared > 0) { None } else { Cut::opening(self.mode, self.tick) };
        self.announcer.reset();
        self.waited = 0;
        self.voices = self.picks.map(|slot| voices::Bank::read(&self.root, slot));
        self.replay = Default::default();
        if self.mode == Mode::TimeAttack && self.series.cleared == 0 {
            self.series.rival = self.records.course(self.variant, self.series.stages);
        }
        self.fight = Some(fight);
        self.scene = Some(scene);
        self.screen = Screen::Fight;
        self.pause = None;
        Ok(())
    }
    fn live(&self) -> bool {
        self.versus.is_some()
    }
    fn leave(&mut self) {
        self.select = view::Lineup::default();
        self.scene = None;
        self.cut = None;
        self.fight = None;
        self.versus = None;
        self.replay = Default::default();
        self.voices = Default::default();
        self.pause = None;
        self.ready = [false; 2];
        self.series = Series::default();
        self.new_record = false;
        self.entry = None;
        if self.mode == Mode::WeaponMaster {
            self.master_home();
        } else {
            self.roster();
        }
    }
    fn available(&self, id: usize) -> bool {
        roster::available(id, self.unlock_all) || self.campaign.profile.unlocked(id)
    }
    /// Whether Character Select has a fighter in this mode: three are only for matches of two and for Practice.
    fn selectable(&self, id: usize) -> bool {
        self.available(id) && !(matches!(id, 20..=22) && matches!(self.mode, Mode::Arcade | Mode::TimeAttack | Mode::Survival | Mode::WeaponMaster))
    }
    fn roster(&mut self) {
        (self.arming, self.arms) = ([false; 2], [0; 2]);
        if !self.on_reel(self.spot) {
            (self.spot, self.look) = (1, 0);
        }
        for (i, default) in [0, 2].into_iter().enumerate() {
            if !self.selectable(self.picks[i]) {
                self.pick(i, default);
            }
        }
        self.random = [false; 2];
        self.sizing = self.mode.team();
        self.asks = None;
        self.entered = self.tick;
        self.screen = Screen::Roster;
    }
    /// A mode was chosen in the menu.
    fn begin_mode(&mut self) {
        self.ready = [false; 2];
        self.series = Series::default();
        self.default_second_outfit();
        self.team_size = self.team_size.min(self.mode.max_team());
        if self.mode == Mode::WeaponMaster {
            (self.campaign.run, self.campaign.world) = (None, true);
            self.master_home();
        } else {
            self.roster();
        }
    }
    // Selecting a mode in the menu can change the default even if
    // neither player moved their cursor. Keep explicit player choices.
    fn default_second_outfit(&mut self) {
        if !self.p2_outfit_selected {
            self.outfits[1] = default_outfit(self.mode, self.picks, 1, costume_count(&self.root, self.picks[1]));
        }
    }
    fn pick(&mut self, seat: usize, fighter: usize) {
        if self.picks[seat] != fighter {
            self.picks[seat] = fighter;
            if seat == 1 {
                self.p2_outfit_selected = false;
            } else {
                self.outfits[0] = 0;
            }
            self.default_second_outfit();
        }
    }
    fn choose_member(&mut self, seat: usize) {
        let pick = Pick { fighter: self.picks[seat], outfit: self.outfits[seat], arms: self.arms[seat] };
        if !self.series.push(seat, pick, self.team_size) {
            return;
        }
        self.ready[seat] = self.series.teams[seat].len() == self.team_size;
    }
    /// What a decided match adds to the records.
    fn update_record(&mut self) {
        let Some(fight) = &self.fight else { return };
        let Some(result) = fight.result.filter(|_| fight.match_over() && fight.finished == 0) else { return };
        if self.live() || matches!(self.mode, Mode::Watch | Mode::Practice) {
            return;
        }
        let two = self.mode.versus();
        for seat in 0..=usize::from(two) {
            self.records.used(self.picks[seat]);
            if self.mode == Mode::Versus {
                self.records.met(self.variant >= EXTRA, self.picks[seat], if result == 2 { 2 } else { usize::from(result != seat) });
            }
        }
        if result == 0 {
            self.series.beaten.push(self.picks[1]);
            self.series.splits.push(self.series.elapsed);
        }
        if let Some(list) = List::of(self.mode, self.variant).filter(|_| result == 0) {
            let wins = self.series.cleared + 1;
            let done = wins == self.series.stages && self.series.remaining(1) == 1;
            if done || list.counts() {
                let count = if list.counts() { wins } else { self.series.teams[0].len() as u32 };
                let hero = self.series.teams[0].first().map_or(self.picks[0], |p| p.fighter);
                self.new_record |= self.records.enter(list, hero, Run { ticks: self.series.elapsed, count, name: String::new() });
                if self.mode == Mode::TimeAttack {
                    self.records.finish(self.variant, &self.series.splits);
                }
            }
        }
        keep("records", &self.records);
    }
    /// What follows a run: Arcade's ending when it was won, the name of a new record (over the ending's pictures if
    /// there are any) and the ranking.
    fn close_run(&mut self, list: List, won: bool) {
        self.records.ran(list, won);
        keep("records", &self.records);
        let lead = self.series.teams[0].first().copied().unwrap_or_default();
        let hero = lead.fighter;
        if self.new_record {
            let rank = self.ranking(list).iter().position(|r| r.0 == hero).unwrap_or(0);
            self.entry = Some(entry::Entry::new(list, hero, rank));
        }
        if won && self.mode == Mode::Arcade {
            self.cinema = cinema::Player::finale(&self.root, hero).ok();
        }
        self.cut = Some(Cut { shot: Shot::Naming, tick: 0, take: 0 });
        if self.counted()
            && let Err(e) = self.pose(lead)
        {
            kumite_sdk::log(&format!("result: {e:#}"));
        }
    }
    /// What comes after such a scene.
    fn after(&mut self, cut: Cut) {
        let shot = match cut.shot {
            Shot::Result => {
                self.cut = Some(Cut { shot: Shot::Parting(cut.tick), ..cut });
                return;
            }
            Shot::Naming if self.entry.is_some() => Shot::Naming,
            Shot::Naming if self.mode == Mode::Arcade && self.series.finished == Some(0) => Shot::End,
            Shot::Naming | Shot::End | Shot::Parting(_) => Shot::Ranking(List::of(self.mode, self.variant).map_or(0, |list| self.ranking(list).len())),
            _ => return self.end_run(),
        };
        self.cut = Some(Cut { shot, tick: 0, take: 0 });
        if matches!(shot, Shot::Ranking(_)) {
            self.announce();
        }
    }
    /// After the ranking: the title screen.
    fn end_run(&mut self) {
        self.leave();
        self.screen = Screen::Title;
    }
    /// Whether the name of a new record is being entered.
    fn naming(&self) -> bool {
        self.entry.is_some() && self.cinema.as_ref().map_or(matches!(self.cut, Some(Cut { shot: Shot::Naming | Shot::Result, .. })), |c| matches!(c.item, cinema::Item::Story(_)))
    }
    fn write_name(&mut self, pad: u16) {
        if !self.naming() {
            return;
        }
        let Some(entry) = &mut self.entry else { return };
        let (list, fighter) = (entry.list, entry.fighter);
        if let Some(name) = entry.step(pad, &self.names[fighter]) {
            self.records.sign(list, fighter, name);
            keep("records", &self.records);
        }
        if entry.over() {
            self.entry = None;
        }
    }
    fn next_bout(&mut self) -> bool {
        let Some(fight) = &self.fight else {
            return false;
        };
        let Some(winner) = fight.result.filter(|&i| i < 2) else {
            return false;
        };
        if self.mode == Mode::WeaponMaster {
            return self.mission_result(winner == 0, fight.actors[0].life, fight.time_limit().saturating_sub(fight.time));
        }
        let cleared = self.series.cleared;
        // (half of an endless round's time is left)
        let left = if fight.limit == usize::MAX { 0.5 } else { 1. - fight.time as f32 / fight.limit as f32 };
        if !self.series.advance(winner, (fight.actors[winner].life * rules::LIFE + fight.life - 1) / fight.life, left.max(0.)) {
            match List::of(self.mode, self.variant) {
                Some(list) => self.close_run(list, winner == 0),
                None => self.leave(),
            }
            return false;
        }
        if self.series.cleared > cleared {
            self.go_there();
        }
        true
    }
    /// To the arena the mode names, if it does.
    fn go_there(&mut self) {
        if let Some(at) = self.series.stage.and_then(|stage| STAGES.iter().position(|&s| s == stage)) {
            self.stage = at;
        }
    }
    fn end_cinema(&mut self, all: bool) {
        let ended = self.cinema.take();
        if !all {
            self.cinema = ended.and_then(|player| player.next(&self.root))
        }
        self.track.reset();
        self.cue = None;
    }
    fn choose(&mut self, side: usize, key: Key) -> bool {
        if let Some(player) = self.cinema.as_mut() {
            if player.input(key) {
                self.end_cinema(key == Key::Back)
            }
            return false;
        }

        let confirm = matches!(key, Key::Start | Key::Button(0..=2));
        let back = matches!(key, Key::Back | Key::Button(3));
        let s = side.min(1);
        match self.screen {
            Screen::Title => {
                if confirm {
                    self.screen = Screen::Mode;
                }
            }
            Screen::Mode => self.mode_key(key),
            Screen::Settings => self.settings_key(key),
            Screen::Records => self.records_key(key),
            Screen::Master => return self.master_menu(key),
            Screen::Roster => {
                let (confirm, back) = (menu::confirms(key), menu::backs(key));
                let seat = if self.mode.versus() { s } else { usize::from(self.ready[0]) };
                if let Some(answer) = &mut self.asks {
                    *answer = menu::moved(*answer, 2, key);
                    if back || confirm {
                        if confirm && *answer == 0 {
                            self.screen = Screen::Mode;
                            self.ready = [false; 2];
                        }
                        self.asks = None;
                    }
                } else if self.sizing {
                    match key {
                        Key::Left => self.team_size = (self.team_size - 1).max(1),
                        Key::Right => self.team_size = (self.team_size + 1).min(self.mode.max_team()),
                        _ if confirm => (self.sizing, self.entered) = (false, self.tick),
                        _ if back => (self.asks, self.since) = (Some(1), self.tick),
                        _ => {}
                    }
                } else if self.arming[seat] && !confirm {
                    if back {
                        (self.arming[seat], self.entered) = (false, self.tick);
                    } else {
                        self.rearm(seat, key);
                    }
                } else if back {
                    if self.mode.team() {
                        if let Some(last) = self.series.teams[seat].pop() {
                            self.picks[seat] = last.fighter;
                            self.outfits[seat] = last.outfit;
                            self.arms[seat] = last.arms;
                            self.p2_outfit_selected |= seat == 1;
                            self.ready[seat] = false;
                        } else if self.series.teams[1 - seat].is_empty() {
                            self.sizing = true;
                        }
                    } else if self.ready[seat] {
                        self.ready[seat] = false
                    } else if self.ready[0] && !self.mode.versus() {
                        self.ready[0] = false
                    } else {
                        (self.asks, self.since) = (Some(1), self.tick);
                    }
                } else if !self.ready[seat] {
                    if key == Key::Button(0) && !self.arming[seat] {
                        self.p2_outfit_selected |= seat == 1;
                        if self.random[seat] {
                            return false;
                        }
                        self.outfits[seat] = (self.outfits[seat] + 1) % costume_count(&self.root, self.picks[seat]);
                        return false;
                    }
                    if !self.arming[seat] {
                        self.point(seat, key);
                    }
                    if confirm {
                        self.draw_lot(seat);
                        let chosen = self.picks[seat];
                        if self.variant >= EXTRA && self.campaign.book.about.get(chosen).is_some_and(|a| a.first().is_some_and(|t| !t.is_empty())) && !std::mem::take(&mut self.arming[seat]) {
                            if !self.mode.team() || self.series.free(seat, chosen) {
                                (self.arming[seat], self.arms[seat], self.entered) = (true, 0, self.tick);
                            }
                            return false;
                        }
                        self.entered = self.tick;
                        if self.mode.team() {
                            let len = self.series.teams[seat].len();
                            self.choose_member(seat);
                            if self.series.teams[seat].len() == len {
                                return false;
                            }
                        } else {
                            self.ready[seat] = true;
                        }
                        self.name = voices::name(&self.root, chosen, seat);
                        if self.mode.single() && self.ready[0] {
                            let hero = Pick { fighter: self.picks[0], outfit: self.outfits[0], arms: self.arms[0] };
                            let route = self.route(self.series.teams[0].first().map_or(hero.fighter, |p| p.fighter));
                            self.series.enter(hero, route);
                            self.ready[1] = true;
                        }
                        if self.ready == [true; 2] {
                            for (i, team) in self.series.teams.iter().enumerate() {
                                if let Some(lead) = team.first() {
                                    self.picks[i] = lead.fighter;
                                    self.outfits[i] = lead.outfit;
                                    self.arms[i] = lead.arms;
                                }
                            }
                            if !self.fixed_stage && self.mode.single() {
                                self.go_there();
                                return true;
                            }
                            if !self.fixed_stage && !self.settings.stages {
                                self.spot = 0;
                                self.arena();
                                return true;
                            }
                            self.screen = Screen::Arena
                        }
                    }
                }
            }
            Screen::Arena => {
                let (confirm, back) = (menu::confirms(key), menu::backs(key));
                if matches!(key, Key::Up | Key::Down) {
                    self.roll(key == Key::Down);
                }
                if matches!(key, Key::Left | Key::Right) {
                    self.turn(key == Key::Right);
                }
                if back {
                    self.series = Series::default();
                    self.ready = [false; 2];
                    self.roster()
                }
                if confirm {
                    if !self.fixed_stage {
                        self.arena();
                    }
                    return true;
                }
            }
            Screen::Meeting => {
                if back {
                    self.leave();
                } else {
                    return confirm && self.tick > self.entered + 20;
                }
            }
            Screen::Fight => {
                if self.live() {
                    if key == Key::Back || (confirm && self.fight.as_ref().is_some_and(|f| f.match_over() && f.finished > 55)) {
                        self.leave();
                    }
                    return false;
                }
                if self.pause.is_some() {
                    self.pause_key(key);
                } else if let Some(show) = &mut self.training.show {
                    if key == Key::Button(0) {
                        show.data = !show.data;
                    } else if key == Key::Start || menu::backs(key) {
                        self.pause = self.training.hide();
                        self.since = self.tick;
                    }
                } else if key == Key::Back && (self.cut.is_some() || self.fight.as_ref().is_some_and(Fight::match_over)) {
                    self.leave()
                } else if confirm && self.replay.skip() {
                    return false;
                } else if let (Some(cut), Some(fight)) = (self.cut, &self.fight) {
                    if matches!(cut.shot, Shot::Ranking(_) | Shot::End | Shot::Result | Shot::Parting(_)) {
                        let since = if let Shot::Parting(since) = cut.shot { since } else { 0 };
                        if confirm && cut.tick > since + 20 {
                            self.after(cut);
                        }
                    } else if matches!(cut.shot, Shot::Continue(_)) {
                        // The same match again.
                        self.series.life = [rules::LIFE; 2];
                        return confirm && cut.tick > 20;
                    } else if cut.holding(fight) {
                        if confirm {
                            return !self.offer() && self.next_bout();
                        }
                    } else if key == Key::Start {
                        self.cut = match cut.shot {
                            Shot::Victory(_) => Some(Cut { tick: cut.duration(fight) - 1, ..cut }),
                            _ => None,
                        };
                    }
                } else if let Some(fight) = &self.fight
                    && fight.match_over()
                {
                    if confirm && fight.finished > 20 {
                        return !self.offer() && self.next_bout();
                    }
                } else if let Some(lesson) = self.fight.as_mut().and_then(|f| f.mission.as_mut()?.lesson.as_mut()).filter(|l| key == Key::Start && l.talks()) {
                    lesson.skip();
                } else if matches!(key, Key::Start | Key::Back) {
                    self.open_pause(side);
                }
            }
        }
        false
    }
    /// The fighters of the select screens and the VS screen.
    fn standing(&mut self, r: &Sdk) -> Result<Option<kumite_sdk::scene::Scene>> {
        if !matches!(self.screen, Screen::Roster | Screen::Arena | Screen::Meeting) {
            self.select = view::Lineup::default();
            return Ok(None);
        }
        let chosen = self.screen != Screen::Roster;
        let (first, meeting) = (self.ready[0] || chosen, self.screen == Screen::Meeting && self.tick >= self.entered);
        for seat in 0..2 {
            // (the places of a team stand in their fighters' stead)
            let shown = (chosen || !self.mode.team()) && !self.arming[seat] && (seat == 0 || meeting || self.mode.versus() || (first && !self.mode.single()));
            let who = (shown && (chosen || !self.random[seat])).then_some((self.picks[seat], self.outfits[seat]));
            self.select.point(seat, who, self.ready[seat] || chosen, self.tick);
            self.select.arm(seat, self.arming[seat].then_some((self.picks[seat], self.arms[seat])), self.tick);
        }
        if meeting {
            return self.select.versus(&self.root, r, menu::meeting(self.mode, self.series.cleared), self.tick - self.entered).map(Some);
        }
        self.select.scene(&self.root, r, self.tick, menu::flames(self.mode)).map(Some)
    }
    fn draw(&mut self, size: [f32; 2]) -> Result<()> {
        if self.party.is_some() {
            return self.draw_party(size);
        }
        let r = Sdk { aspect: size[0] / size[1] };
        let camera = if let (None, Some(fight), Some(scene)) = (&self.cinema, &self.fight, &mut self.scene) {
            let (state, progress) = self.replay.current().map_or((fight, None), |(f, t)| (f, Some(t)));
            let cut = self.cut.filter(|_| progress.is_none());
            let speech = cut.map_or(0., |c| voices::Bank::speech(&self.voices, c, state));
            Some(scene.prepare(&r, state, cut, progress, speech)?)
        } else {
            None
        };
        let standing = self.standing(&r)?;
        let p = Painter::new(size);
        hud::paint(self, &p)?;
        if let Some(text) = self.versus.as_ref().map(|v| v.status().text).filter(|t| !t.is_empty()) {
            let (at, font) = (p.screen.center_bottom() - vec2(0., 14.), FontId::proportional(15.));
            p.text(at + vec2(1., 1.), Align2::CENTER_CENTER, &text, font, Color32::BLACK);
            p.text(at, Align2::CENTER_CENTER, &text, font, Color32::WHITE);
        }
        p.show();
        kumite_sdk::scene::show(match (camera, &self.scene) {
            (Some(camera), Some(scene)) => Some(scene.draw(camera)),
            _ => standing,
        });
        Ok(())
    }
}
/// The ticks a chosen fighter is seen near before the VS screen, and those of the VS screen.
const CHOSEN: usize = 50;
const MEETING: usize = 170;
/// What both players of a match must have the same.
fn fingerprint(game: &Play) -> Result<u64> {
    let stage = STAGES[game.stage];
    let mut styles = std::collections::BTreeSet::new();
    for (i, id) in game.picks.into_iter().enumerate() {
        if matches!(id, 18 | 19) {
            let seed = stage + 3 * i + game.picks[1 - i] % 18;
            styles.extend([0, 7, 13].map(|delta| (seed + delta) % 18));
        } else {
            styles.insert(id);
        }
    }
    let key = format!("sc2-pak|{:?}|{:?}|{}", game.picks, game.outfits, stage);
    assets_hash(&game.root, &key, Some(stage), &game.picks, styles)
}

// The pack manifest alone cannot distinguish different revisions of a style's
// commands, hit shapes and motion bank. Use the same inputs for guest fighters.
pub fn assets_hash(root: &Path, key: &str, stage: Option<usize>, fighters: &[usize], styles: std::collections::BTreeSet<usize>) -> Result<u64> {
    let mut hash = 0xcbf29ce484222325_u64;
    let mut add = |data: &[u8]| {
        for &v in data {
            hash = (hash ^ u64::from(v)).wrapping_mul(0x100000001b3);
        }
    };
    // Game revisions can share a Cargo version. Mix the simulation
    // revision into Versus, spectator and Cross-fight sessions so older
    // combat rules cannot enter the same match.
    add(b"sc2-combat-v14");
    add(key.as_bytes());
    if let Some(stage) = stage {
        add(&data::record(root, 3, if stage == 398 { 370 } else { stage })?);
    }
    if !fighters.is_empty() {
        add(&data::record(root, 4, 0)?);
    }
    for &id in fighters {
        add(&data::record(root, 4, fighter_slot(id))?);
    }
    for id in styles {
        add(&data::record(root, 1, FIGHTER_IDS[id] as usize)?);
        for offset in [16, 28] {
            add(&data::record(root, 4, fighter_slot(id) + offset)?);
        }
    }
    Ok(hash)
}

impl Play {
    /// A key. True: a menu took it, and what is held with it.
    fn command(&mut self, side: usize, key: Key) -> Result<bool> {
        // (in a match the attacks and directions are the fighter's)
        let menu = self.screen != Screen::Fight
            || self.notices.is_some()
            || self.pause.is_some()
            || self.training.show.is_some()
            || matches!(key, Key::Start | Key::Back)
            || self.fight.as_ref().is_some_and(Fight::match_over);
        if side > 1 || !menu || self.naming() {
            return Ok(false);
        }
        if self.cinema.is_none() && self.read_notice(menu::confirms(key)) {
            self.cue = Some(0);
            return Ok(true);
        }
        if self.cinema.is_none() && self.screen == Screen::Title && key == Key::Back {
            kumite_sdk::exit("");
            return Ok(true);
        }
        if self.cinema.is_none() && self.screen != Screen::Fight {
            self.cue = Some(0);
        }
        if self.screen == Screen::Fight && matches!(key, Key::Start | Key::Back) {
            voices::quiet();
        }
        if self.choose(side, key) {
            if self.screen == Screen::Meeting {
                self.start(&Sdk::default())?;
            } else {
                self.meet()?;
            }
        }
        Ok(true)
    }

    fn music(&mut self) {
        if let Some(movie) = self.cinema.as_mut().filter(|m| matches!(m.item, cinema::Item::Movie(_))) {
            if self.track.reset() {
                kumite_sdk::music(48000, None, 1., &[]);
            }
            movie.play_sound();
        } else {
            let id = if let Some(movie) = &self.cinema {
                movie.track()
            } else {
                match self.screen {
                    Screen::Master if matches!(self.campaign.view, master::View::Name(_) | master::View::Sign(_)) => 1,
                    Screen::Title | Screen::Mode | Screen::Settings | Screen::Records => 1,
                    Screen::Master | Screen::Roster | Screen::Arena | Screen::Meeting => 2,
                    // (a jingle, once)
                    Screen::Fight if self.counted() => {
                        if self.mode == Mode::TimeAttack {
                            8
                        } else {
                            68
                        }
                    }
                    Screen::Fight => {
                        let destined = self.mode == Mode::Arcade && self.series.cleared == 6;
                        soundtrack::battle(STAGES[self.stage], destined.then(|| FIGHTER_IDS[self.picks[1]]), self.mode == Mode::WeaponMaster)
                    }
                }
            };
            self.track.update(&self.root, id);
        }
        kumite_sdk::duck(self.paused());
    }

    fn update(&mut self, input: &Input) -> Result<()> {
        if self.party.is_some() {
            return self.party_tick(input);
        }
        if input.blurred && self.screen == Screen::Fight && self.cinema.is_none() && !self.live() {
            if self.pause.is_none() {
                self.open_pause(0);
            }
            if let Some(pause) = &mut self.pause {
                pause.still = true;
            }
        }
        self.records.played = self.records.played.saturating_add(1);
        // (the picture's shape matters only when it is drawn)
        if self.screen == Screen::Meeting && self.tick >= self.entered + MEETING {
            self.start(&Sdk::default())?;
        }
        if self.screen == Screen::Fight && self.fight.is_none() {
            self.start(&Sdk::default())?;
            if let (Some(demo), Some(fight)) = (&self.demo, &mut self.fight) {
                demo.begin(fight)?;
                self.cut = demo.cut.or_else(|| self.cut.map(|c| Cut { take: demo.take, ..c }));
            }
        }
        let mut taken = false;
        for &(side, key) in &input.keys {
            taken |= self.command(usize::from(side), key)?;
        }
        if taken {
            kumite_sdk::release_keys();
        }
        kumite_sdk::share_keyboard(self.mode.versus());
        if let Some(Err(e)) = self.cinema.as_mut().map(|m| m.load(&self.root, true)) {
            kumite_sdk::log(&format!("cinematic: {e:#}"));
            self.end_cinema(false);
        }
        self.music();
        self.write_name(input.pads[0]);
        let naming = self.naming();
        if let Some(movie) = &mut self.cinema {
            // (the last picture stays until the name is written)
            movie.waits = naming;
            if movie.step().unwrap_or_else(|e| {
                kumite_sdk::log(&format!("cinematic: {e:#}"));
                true
            }) && !naming
            {
                self.end_cinema(false);
            }
            return Ok(());
        }
        self.tick = self.tick.wrapping_add(1);
        if self.notices.is_some() {
            return Ok(());
        }
        if self.screen == Screen::Mode {
            let shows = self.shows();
            if shows != self.menu.shows {
                self.menu = menu::Menu::at(self.mode, self.variant, shows);
            }
        }
        if !self.paused() && self.replay.tick() {
            return Ok(());
        }
        let pads = if taken || self.pause.is_some() { [0; 2] } else { [input.pads[0], input.pads[1]] };
        if self.screen == Screen::Master {
            self.master_tick();
        } else {
            self.advance(pads.map(pad))?;
        }
        self.sound();
        Ok(())
    }
    fn sound(&mut self) {
        if let Some(name) = self.name.take() {
            kumite_sdk::voice(4, &name);
        }
        if let Some(sound) = self.cue.take().and_then(|i| self.sounds.get(i)?.as_ref()) {
            kumite_sdk::sound(sound);
        }
    }

    /// The match or its cinematic, one tick on.
    fn advance(&mut self, mut input: [Pad; 2]) -> Result<()> {
        if self.paused() {
            return Ok(());
        }
        let live = self.live();
        let Some(fight) = &mut self.fight else { return Ok(()) };
        if let Some(cut) = self.cut {
            voices::Bank::cut(&self.voices, cut, fight);
            self.cut = cut.step(fight);
            match cut.shot {
                Shot::Victory(i) if cut.tick == 24 => {
                    let pcm = if self.mode.single() { self.announcer.outcome(Some(i == 0)) } else { voices::name(&self.root, self.picks[i], i) };
                    if let Some(pcm) = pcm {
                        kumite_sdk::voice(5, &pcm);
                    }
                }
                Shot::Victory(_) if cut.tick == 74 && !self.mode.single() => {
                    if let Some(pcm) = self.announcer.outcome(None) {
                        kumite_sdk::voice(5, &pcm);
                    }
                }
                Shot::Continue(_) if cut.tick % NUMBER == 0 => {
                    if let Some(pcm) = self.announcer.number(9 - cut.tick / NUMBER) {
                        kumite_sdk::voice(5, &pcm);
                    }
                }
                _ => {}
            }
            if self.cut.is_none() && matches!(cut.shot, Shot::Naming | Shot::End | Shot::Ranking(_) | Shot::Result | Shot::Parting(_)) {
                self.after(cut);
                return Ok(());
            }
            if self.cut.is_none() && fight.match_over() {
                return self.go_on();
            }
            if cut.holding(fight) {
                self.waited += 1;
                if !self.mode.versus() {
                    return self.go_on();
                }
                if self.waited == 10 * NUMBER {
                    self.leave();
                    self.screen = Screen::Mode;
                }
            }
            return Ok(());
        }
        if self.mode == Mode::Watch || self.demo.as_ref().is_some_and(|d| d.cpu && !fight.training) {
            input[0] = fight.cpu(0)
        }
        if self.mode.single() || self.mode == Mode::Watch {
            input[1] = fight.cpu(1)
        }
        if let Some(demo) = &mut self.demo {
            demo.play(&mut input);
        }
        if fight.result.is_none() && fight.opening == 0 {
            self.series.elapsed = self.series.elapsed.saturating_add(1);
        }
        let before = fight.actors.each_ref().map(|p| (p.action, p.frame));
        if fight.training {
            self.training.inputs(fight, &mut input);
        }
        if let Some(versus) = &mut self.versus {
            if let Kind::Apart { seat } = versus.kind {
                input[usize::from(seat)] = input[0];
            }
            let mut bout = Bout(fight.clone());
            let fresh = versus.tick(&mut bout, input.map(bits)).map_err(anyhow::Error::msg)?;
            *fight = bout.0;
            if !fresh {
                return Ok(());
            }
        } else {
            fight.step(input);
        }
        if fight.training {
            self.training.after(fight);
        }
        if !live && !fight.training && !self.mode.timed() && !self.mode.team() {
            self.replay.capture(fight);
        }
        let pending = self.versus.as_ref().map_or(0, |v| v.status().pending as usize);
        if let Some(pcm) = self.announcer.call(fight, pending) {
            kumite_sdk::voice(5, &pcm);
        }
        for (i, prev) in before.into_iter().enumerate() {
            self.voices[i].battle(i, &fight.actors[i], fight.impacts[i].as_ref(), fight.time, prev);
        }
        // One sound per contact tick. A trade must not replay on every
        // frame of the round-end hold.
        if let Some(cue) = fight.impacts.iter().flatten().filter(|hit| hit.age == 0).map(|hit| voices::effect_index(hit, fight.time)).max() {
            self.cue = Some(cue);
        }
        let done = !live && fight.finished == rules::HOLD;
        let over = fight.match_over();
        let winner = fight.result.filter(|&i| i < 2);
        self.update_record();
        if done && let Some(winner) = winner {
            // (a team's next member and Survival's next opponent come at once)
            if over && (self.mode.team() && self.series.remaining(1 - winner) > 1 || self.mode == Mode::Survival && winner == 0) {
                return self.go_on();
            }
            self.cut = Some(Cut::winner(winner, self.tick));
        }
        Ok(())
    }
    /// What follows a decided match by itself.
    fn go_on(&mut self) -> Result<()> {
        if !self.offer() && self.next_bout() {
            self.meet()?;
        }
        Ok(())
    }
    /// Asks once, after a lost Arcade match, whether to go on.
    fn offer(&mut self) -> bool {
        let lost = self.fight.as_ref().is_some_and(|f| f.result == Some(1));
        let asks = self.mode == Mode::Arcade && lost && self.waited < 2;
        if asks {
            self.waited = 2;
            self.cut = Some(Cut { shot: Shot::Continue(0), tick: 0, take: 0 });
        }
        asks
    }
}

/// What the command line asks of a picture's fight (`docs/soulcalibur2.md`).
struct Demo {
    distance: Option<f32>,
    attack: Option<usize>,
    /// The grab's buttons, pressed at the first tick.
    throw: u8,
    guard: bool,
    cpu: bool,
    take: usize,
    cut: Option<Cut>,
}
impl Demo {
    fn new(args: &[String]) -> Result<Self> {
        let opt = |key: &str| args.windows(2).find(|p| p[0] == key).map(|p| p[1].as_str());
        let flag = |k: &str| args.iter().any(|s| s == k);
        let take = opt("--take").map(str::parse).transpose()?.unwrap_or(0);
        let victory = opt("--victory").map(str::parse::<usize>).transpose()?;
        anyhow::ensure!(victory.is_none_or(|seat| (1..=2).contains(&seat)), "--victory expects 1 or 2");
        let throw = match opt("--throw") {
            None => 0,
            Some("a") if flag("--practice") => 9,
            Some("b") if flag("--practice") => 10,
            Some(_) => anyhow::bail!("--throw expects a or b in Practice"),
        };
        Ok(Self {
            distance: opt("--distance").map(str::parse).transpose()?,
            attack: opt("--attack").map(str::parse).transpose()?,
            throw,
            guard: flag("--practice") && flag("--guard"),
            cpu: flag("--cpu-demo"),
            take,
            cut: victory.filter(|_| !flag("--intro")).map(|seat| Cut::winner(seat - 1, take)),
        })
    }
    fn begin(&self, fight: &mut Fight) -> Result<()> {
        if let Some(distance) = self.distance {
            fight.practice_distance(distance)?;
        }
        if let Some(i) = self.attack {
            anyhow::ensure!(i < fight.actors[0].style.strikes.len(), "unknown move");
            fight.actors[0].action = crate::rules::Action::Strike(i);
        }
        Ok(())
    }
    fn play(&mut self, input: &mut [Pad; 2]) {
        input[0].buttons |= std::mem::take(&mut self.throw);
        if self.guard {
            input[1].buttons = 8;
        }
    }
}

/// None: it could not start, and said so.
pub struct Soulcalibur(Option<Box<Play>>);
fn told<T>(r: Result<T>) -> Option<T> {
    r.map_err(|e| kumite_sdk::exit(&format!("Soulcalibur II stopped. {e:#}"))).ok()
}
impl kumite_sdk::Game for Soulcalibur {
    fn new() -> Self {
        kumite_fs::set_source(|path| kumite_sdk::file(path.to_str()?), |path| kumite_sdk::file_size(path.to_str()?));
        Self(told(Play::new(Path::new(ROOT), &kumite_sdk::args())).map(Box::new))
    }
    fn tick(&mut self, input: &Input) {
        if let Some(play) = &mut self.0 {
            told(play.update(input));
        }
    }
    fn draw(&mut self, size: [f32; 2]) {
        if let Some(play) = &mut self.0 {
            told(play.draw(size));
        }
    }
}
#[cfg(all(target_os = "wasi", feature = "game"))]
kumite_sdk::game!(Soulcalibur);

#[cfg(test)]
mod mode_tests {
    use super::*;
    use crate::master::View;
    use crate::rules::LIFE;
    use kumite_sdk::Call;

    /// An engine that keeps the saves, and whose command line asks for no match of two.
    fn engine() {
        let mut saves = std::collections::HashMap::new();
        kumite_sdk::set_handler(move |call| match call {
            Call::SaveRead(name) => saves.get(name).cloned(),
            Call::SaveWrite { name, data } => {
                saves.insert(name.to_owned(), data.to_vec());
                Some(vec![])
            }
            // (`Ok(Kind::None)` in postcard)
            Call::VersusOpen { .. } => Some(vec![0, 0]),
            _ => None,
        });
    }

    #[test]
    #[ignore = "uses a US pack in OK_SC2"]
    fn controller_and_cli_select_cpu_level() -> Result<()> {
        let root = PathBuf::from(std::env::var_os("OK_SC2").context("set OK_SC2")?);
        for value in ["0", "11", "-1", "high"] {
            assert!(Play::new(&root, &["--cpu-level".into(), value.into()]).is_err());
        }
        let mut g = Play::new(&root, &["--cpu-level".into(), "10".into()])?;
        g.choose(0, Key::Start);
        assert_eq!(g.cpu_level, 10);
        g.choose(0, Key::Start);
        assert_eq!((g.cpu_level, g.mode), (10, Mode::Arcade));
        Ok(())
    }
    fn game(mode: Mode) -> Result<Play> {
        let root = PathBuf::from(std::env::var_os("OK_SC2").context("set OK_SC2")?);
        let mut g = Play::new(&root, &[])?;
        g.menu = menu::Menu::at(mode, 0, menu::Shows { started: true, ..Default::default() });
        g.unlock_all = true;
        g.choose(0, Key::Start);
        assert!(g.screen == Screen::Mode);
        g.choose(0, Key::Start);
        Ok(g)
    }

    fn load(g: &mut Play) -> Result<()> {
        g.fight = Some(g.start_bout()?);
        g.screen = Screen::Fight;
        Ok(())
    }

    fn result(g: &mut Play, winner: usize, life: i32) {
        let f = g.fight.as_mut().unwrap();
        f.result = Some(winner);
        f.wins[winner] = f.target_wins;
        f.actors[winner].life = life;
        f.actors[1 - winner].life = 0;
        f.finished = 28;
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn default_costumes_respect_the_match_and_explicit_overrides() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        engine();
        for (args, pair) in [(vec!["--practice"], [0, 0]), (vec!["--vs"], [0, 1]), (vec!["--p2", "MITSURUGI"], [0, 1]), (vec!["--p2-costume", "2"], [0, 1])] {
            let mut g = Play::new(&root, &args.into_iter().map(String::from).collect::<Vec<_>>())?;
            assert_eq!(g.outfits, pair);
            g.choose(0, Key::Start);
            g.choose(0, Key::Start);
            assert_eq!(g.outfits, pair);
        }
        let mut g = game(Mode::Practice)?;
        g.pick(0, g.picks[1]);
        assert_eq!(g.outfits, [0, 1]);
        g.pick(0, 0);
        assert_eq!(g.outfits, [0, 0]);
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn weapon_master_dungeon_and_team_carryover() -> Result<()> {
        let mut g = game(Mode::WeaponMaster)?;
        g.campaign.profile = Default::default();
        g.campaign.index = 5;
        g.campaign.view = View::Mission(0);
        assert!(!g.choose(0, Key::Start));
        assert_eq!(g.campaign.run.as_ref().unwrap().position, 15);
        assert!(!g.choose(0, Key::Start));
        g.choose(0, Key::Right);
        assert!(g.choose(0, Key::Start));
        load(&mut g)?;
        assert_eq!(g.picks[1], 2);
        result(&mut g, 0, 100);
        assert!(!g.next_bout());
        assert!(g.campaign.view == View::Dungeon);
        assert_eq!(g.campaign.run.as_ref().unwrap().position, 21);
        assert!(!g.campaign.profile.done(5));
        g.choose(0, Key::Left);
        assert_eq!(g.campaign.run.as_ref().unwrap().position, 15);
        g.choose(0, Key::Right);
        g.choose(0, Key::Right);
        assert!(g.choose(0, Key::Start));
        load(&mut g)?;
        assert_eq!(g.fight.as_ref().unwrap().actors[0].life, 100);
        // (a draw gives nothing back)
        let mut again = g.fight.clone().unwrap();
        again.actors[0].life = 7;
        again.reset();
        assert_eq!(again.actors.each_ref().map(|a| a.life), g.fight.as_ref().unwrap().actors.each_ref().map(|a| a.life));
        result(&mut g, 1, 50);
        assert!(!g.next_bout());
        assert!(g.campaign.run.is_none() && !g.campaign.profile.done(5));
        assert!(g.campaign.view == View::Result(0) && g.campaign.profile.record(5) == [0, 1]);
        g.campaign.view = View::Mission(0);
        g.campaign.index = 12;
        assert!(g.choose(0, Key::Start));
        load(&mut g)?;
        let f = g.fight.as_mut().unwrap();
        assert_eq!(f.time_limit(), 30 * 60);
        f.time = 6 * 60;
        result(&mut g, 0, 134);
        assert!(g.next_bout());
        load(&mut g)?;
        assert_eq!(g.fight.as_ref().unwrap().time_limit(), 39 * 60);
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn weapon_master_roster_shop_and_retry_keep_the_fighter() -> Result<()> {
        let mut g = game(Mode::WeaponMaster)?;
        g.campaign.profile = Default::default();
        g.campaign.index = 0;
        g.master_home();
        assert!(matches!(g.campaign.view, View::Heroes(_)));
        g.choose(0, Key::Button(2));
        let hero = g.picks[0];
        // the first chapter is told, then its map comes
        assert!(g.campaign.view == View::Card);
        for _ in 0..3 {
            g.choose(0, Key::Button(2));
        }
        assert!(g.campaign.view == View::Area);
        g.choose(0, Key::Start);
        g.choose(0, Key::Up);
        g.choose(0, Key::Up);
        assert!(g.campaign.view == View::Menu(3));
        g.choose(0, Key::Button(2));
        g.choose(0, Key::Down);
        // (nothing can be paid for yet)
        g.choose(0, Key::Button(2));
        assert!(g.campaign.view == View::Shop(1, None));
        g.campaign.profile.gold = 100_000;
        let (slot, item, price) = g.stock()[1];
        g.choose(0, Key::Button(2));
        g.choose(0, Key::Up);
        g.choose(0, Key::Button(2));
        assert!(g.campaign.profile.owned(slot, item) && g.campaign.profile.gold == 100_000 - price);
        for _ in 0..3 {
            g.choose(0, Key::Back);
        }
        assert!(g.campaign.view == View::Area);
        g.choose(0, Key::Button(2));
        assert!(g.campaign.view == View::Mission(0));
        assert!(g.choose(0, Key::Button(2)));
        load(&mut g)?;
        assert_eq!(g.fight.as_ref().unwrap().mission.as_ref().unwrap().id, 0);
        result(&mut g, 1, 40);
        assert!(!g.next_bout());
        assert!(g.screen == Screen::Master && !g.campaign.profile.done(0));
        assert_eq!(g.picks[0], hero);
        // a won one opens the next stage and its road
        g.tick += 100;
        g.choose(0, Key::Button(2));
        assert!(g.campaign.view == View::Area);
        g.choose(0, Key::Button(2));
        assert!(g.choose(0, Key::Button(2)));
        load(&mut g)?;
        result(&mut g, 0, 40);
        assert!(!g.next_bout());
        assert!(g.campaign.profile.done(0) && !g.campaign.news.is_empty());
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_new_game_is_named_and_told() -> Result<()> {
        let mut g = game(Mode::WeaponMaster)?;
        g.campaign.profile = Default::default();
        g.campaign.profile.gold = 5;
        g.screen = Screen::Mode;
        g.menu = menu::Menu::at(Mode::WeaponMaster, 0, Default::default());
        g.choose(0, Key::Button(2));
        assert!(g.campaign.view == View::Name([0; 2]));
        for key in [Key::Button(2), Key::Start] {
            g.choose(0, key);
        }
        // nothing is held yet: yes is offered; a name that is not right can be changed
        assert!(g.campaign.view == View::Sign(0));
        g.choose(0, Key::Back);
        g.choose(0, Key::Button(2));
        g.choose(0, Key::Start);
        g.choose(0, Key::Button(2));
        assert!((g.campaign.profile.name.as_str(), g.campaign.profile.gold, g.hero()) == ("AA", 0, "AA"));
        assert_eq!(g.cinema.as_ref().unwrap().item, cinema::Item::Tale(0));
        g.choose(0, Key::Start);
        assert!(g.cinema.is_none() && g.campaign.view == View::Tutorial(0));
        for _ in 0..g.campaign.book.tutorial.len() {
            g.choose(0, Key::Button(2));
        }
        assert!(matches!(g.campaign.view, View::Heroes(_)));
        // with a game held, no is offered
        g.master_new();
        g.choose(0, Key::Button(2));
        g.choose(0, Key::Start);
        assert!(g.campaign.view == View::Sign(1));
        g.choose(0, Key::Button(2));
        assert!(g.campaign.view == View::Name([0; 2]) && g.campaign.profile.name == "AA");
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn prizes_double_or_are_lost_and_the_last_mission_ends_the_tale() -> Result<()> {
        let mut g = game(Mode::WeaponMaster)?;
        let fight = |g: &mut Play, index: usize, winner: usize| -> Result<bool> {
            load(g)?;
            assert_eq!(g.fight.as_ref().unwrap().mission.as_ref().unwrap().id, index);
            result(g, winner, 40);
            Ok(g.next_bout())
        };
        let start = |g: &mut Play, index: usize| {
            g.campaign.profile = Default::default();
            (0..index).for_each(|id| _ = g.campaign.profile.complete(id, 0, 0));
            g.campaign.index = index;
            g.campaign.begin();
            g.mission_opponent();
        };
        assert!(g.campaign.book.wager[1].starts_with("Continue") && g.campaign.book.wager[2].starts_with("End"));
        for (answers, last, times) in [(vec![1], 0, 1), (vec![0, 1], 0, 2), (vec![0], 1, 0)] {
            start(&mut g, 18);
            let prize = g.campaign.encounter().gold;
            for answer in &answers {
                assert!(!fight(&mut g, 18, 0)? && g.campaign.view == View::Wager(0));
                (0..*answer).for_each(|_| _ = g.choose(0, Key::Down));
                assert_eq!(g.choose(0, Key::Button(2)), *answer == 0);
            }
            if last == 1 {
                assert!(!fight(&mut g, 18, 1)?);
            }
            assert!(g.campaign.view == View::Result(0));
            assert_eq!((g.campaign.profile.gold, g.campaign.profile.done(18)), (prize * times, times > 0));
        }
        start(&mut g, 38);
        while fight(&mut g, 38, 0)? {}
        // (one more press would skip the ending)
        for _ in 0..4 {
            if g.cinema.is_none() {
                g.tick += 100;
                g.choose(0, Key::Button(2));
            }
        }
        assert_eq!(g.cinema.as_ref().unwrap().item, cinema::Item::Tale(1));
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn fighters_meet_before_a_match() -> Result<()> {
        let mut g = game(Mode::Practice)?;
        g.choose(0, Key::Start);
        g.choose(0, Key::Start);
        assert!(g.screen == Screen::Arena);
        g.choose(0, Key::Down);
        assert!(g.choose(0, Key::Start) && STAGES[g.stage] == menu::REEL[2][0].1);
        g.meet()?;
        assert!(g.screen == Screen::Meeting && g.entered == g.tick && !g.series.teams[1].is_empty());
        assert!(!g.choose(0, Key::Start));
        g.tick += 30;
        assert!(g.choose(0, Key::Start));
        g.choose(0, Key::Back);
        assert!(g.screen == Screen::Roster && g.series.teams[1].is_empty());
        // Straight into the fight when the scenes are skipped.
        g.skip_intro = true;
        g.mode = Mode::Arcade;
        g.meet()?;
        assert!(g.screen == Screen::Fight);
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn two_controllers_can_draft_and_replace_team_members() -> Result<()> {
        let mut g = game(Mode::VersusTeam)?;
        assert!(g.screen == Screen::Roster && g.sizing);
        g.choose(0, Key::Left);
        assert_eq!(g.team_size, 2);
        // Leaving is asked first, No being chosen.
        g.choose(0, Key::Back);
        g.choose(0, Key::Start);
        assert!(g.screen == Screen::Roster && g.sizing && g.asks.is_none());
        for key in [Key::Back, Key::Up, Key::Start] {
            g.choose(0, key);
        }
        assert!(g.screen == Screen::Mode);
        g.begin_mode();
        g.choose(0, Key::Start);
        g.choose(0, Key::Button(0));
        g.choose(0, Key::Start);
        g.choose(1, Key::Start);
        // (nobody twice)
        g.choose(0, Key::Start);
        assert_eq!(g.series.teams[0].len(), 1);
        g.choose(1, Key::Back);
        assert!(g.series.teams[1].is_empty());
        g.choose(1, Key::Start);
        g.choose(0, Key::Right);
        g.choose(0, Key::Start);
        assert!(g.ready[0] && !g.ready[1]);
        g.choose(1, Key::Left);
        let second = g.picks[1];
        g.choose(1, Key::Start);
        assert!(g.screen == Screen::Arena && g.choose(0, Key::Start));
        assert_eq!(g.picks, [0, 2]);
        assert_eq!(g.outfits, [1, 1]);
        load(&mut g)?;
        assert_eq!(g.picks, [0, 2]);
        assert_eq!(g.outfits, [1, 1]);
        assert_eq!(g.fight.as_ref().unwrap().target_wins, 1);
        result(&mut g, 0, 88);
        assert!(g.choose(0, Key::Start));
        load(&mut g)?;
        assert_eq!(g.picks, [0, second]);
        assert_eq!(g.fight.as_ref().unwrap().actors[0].life, 88 + 124);
        result(&mut g, 0, 7);
        assert!(!g.choose(0, Key::Start));
        assert!(g.screen == Screen::Roster && g.fight.is_none());
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn locked_roster_skips_hidden_team_members_after_a_cpu_fight() -> Result<()> {
        let mut g = game(Mode::VersusTeam)?;
        g.unlock_all = false;
        g.team_size = 8;
        g.picks = [19, 18];
        g.begin_mode();
        g.choose(0, Key::Start);
        assert_eq!(g.picks, [0, 2]);
        for i in 0..8 {
            for seat in 0..2 {
                g.random[seat] = i > 0;
                g.choose(seat, Key::Start);
                assert!(roster::available(g.series.teams[seat][i].fighter, false));
            }
        }
        assert!(g.screen == Screen::Arena);
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn skipping_an_entrance_or_victory_does_not_pause_or_restart() -> Result<()> {
        assert!(Cut::opening(Mode::Practice, 0).is_none());
        let mut g = game(Mode::TimeAttack)?;
        g.choose(0, Key::Start);
        load(&mut g)?;
        let fight = g.fight.as_ref().unwrap();
        let mut cut = Cut::opening(g.mode, 0);
        let mut stages = Vec::new();
        while let Some(frame) = cut {
            if frame.tick == 0 {
                stages.push(frame.shot);
            }
            cut = frame.step(fight);
        }
        assert_eq!(stages, [Shot::Arena, Shot::Entrance(0), Shot::Entrance(1)]);
        g.cut = Cut::opening(g.mode, 0);
        assert!(!g.choose(0, Key::Start));
        assert!(g.cut.is_none() && g.pause.is_none());
        assert_eq!(g.fight.as_ref().unwrap().time, 0);
        assert_eq!(g.series.elapsed, 0);
        result(&mut g, 1, 20);
        g.cut = Some(Cut::winner(1, 0));
        assert!(!g.choose(0, Key::Start));
        assert!(g.screen == Screen::Fight && g.fight.as_ref().unwrap().match_over());
        assert!(g.cut.unwrap().holding(g.fight.as_ref().unwrap()) && g.pause.is_none());
        assert!(!g.choose(0, Key::Start));
        assert!(matches!(g.cut, Some(Cut { shot: Shot::Naming, .. })));
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn the_pause_menus_do_what_they_say() -> Result<()> {
        engine();
        let mut g = game(Mode::Practice)?;
        load(&mut g)?;
        let press = |g: &mut Play, keys: &[Key]| keys.iter().for_each(|&k| assert!(!g.choose(0, k)));
        let (ok, back) = (Key::Button(2), Key::Button(1));
        press(&mut g, &[Key::Start]);
        assert!(g.paused());
        press(&mut g, &[back]);
        assert!(!g.paused());
        // Practice Options: against the CPU, then the drill STAND GUARD once that can be chosen again.
        press(&mut g, &[Key::Start, Key::Down, Key::Down, ok, Key::Down, Key::Right, Key::Down]);
        assert!(g.training.setup.cpu);
        press(&mut g, &[Key::Right, Key::Up, Key::Left, Key::Down, ok, Key::Down, ok, Key::Down, Key::Down, ok]);
        assert!(!g.training.setup.cpu && g.training.setup.level == 2 && g.training.setup.drill == (0, 1));
        press(&mut g, &[back, back, Key::Down, ok, Key::Down, ok]);
        assert!(!g.paused() && g.training.show.as_ref().is_some_and(|s| s.at == (0, 1) && s.data));
        press(&mut g, &[Key::Button(0), back]);
        assert!(g.paused() && g.training.show.is_none());
        press(&mut g, &[back, Key::Down, Key::Down, ok, ok]);
        assert!(g.paused() && g.screen == Screen::Fight);
        press(&mut g, &[ok, Key::Up, ok]);
        assert!(g.screen == Screen::Title && g.pause.is_none() && g.fight.is_none());

        // Against the clock there is only the question, and the clock goes on.
        let mut g = game(Mode::TimeAttack)?;
        g.choose(0, Key::Start);
        load(&mut g)?;
        g.cut = None;
        press(&mut g, &[Key::Start]);
        assert!(g.pause.is_some() && !g.paused());
        press(&mut g, &[ok]);
        assert!(g.pause.is_none() && g.screen == Screen::Fight);
        g.update(&Input { blurred: true, ..Default::default() })?;
        assert!(g.paused());
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn a_lost_arcade_match_can_be_continued_until_the_count_ends() -> Result<()> {
        engine();
        for goes_on in [true, false] {
            let mut g = game(Mode::Arcade)?;
            g.choose(0, Key::Start);
            load(&mut g)?;
            let opponent = g.picks[1];
            assert_eq!(g.fight.as_ref().unwrap().opening, rules::CALL);
            result(&mut g, 1, 10);
            let until = |g: &mut Play, there: &dyn Fn(&Play) -> bool| {
                (0..5000).any(|_| {
                    g.replay.skip();
                    g.advance(Default::default()).unwrap();
                    there(g)
                })
            };
            assert!(until(&mut g, &|g| matches!(g.cut, Some(Cut { shot: Shot::Continue(0), tick: 30, .. }))));
            if goes_on {
                assert!(g.choose(0, Key::Start));
                assert_eq!((g.picks[1], g.series.cleared, g.series.finished), (opponent, 0, None));
            } else {
                assert!(until(&mut g, &|g| matches!(g.cut, Some(Cut { shot: Shot::Over(0), .. }))));
                assert!(until(&mut g, &|g| matches!(g.cut, Some(Cut { shot: Shot::Ranking(24), .. }))));
                assert!(until(&mut g, &|g| g.screen == Screen::Title) && g.fight.is_none());
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires OK_SC2"]
    fn arcade_ends_with_the_rival_then_inferno() -> Result<()> {
        let mut g = game(Mode::Arcade)?;
        g.choose(0, Key::Start);
        for n in 0..8 {
            load(&mut g)?;
            if n == 6 {
                assert_eq!((g.names[g.picks[1]].as_str(), STAGES[g.stage]), ("TAKI", 62));
            }
            if n == 7 {
                assert_eq!((g.names[g.picks[1]].as_str(), STAGES[g.stage]), ("INFERNO", 160));
            }
            result(&mut g, 0, 10);
            g.new_record = g.records.enter(List::Arcade, 0, Run { ticks: 1, ..Run::default() }) || n > 0;
            assert_eq!(g.choose(0, Key::Start), n < 7);
        }
        // The ending with the name of the record over it, GAME OVER, the ranking and the title screen.
        assert_eq!(g.cinema.as_ref().unwrap().item, cinema::Item::Movie(2));
        assert!(g.entry.is_some() && !g.naming());
        g.choose(0, Key::Start);
        assert_eq!(g.cinema.as_ref().unwrap().item, cinema::Item::Story(0));
        let tick = |g: &mut Play, n: usize, pad: u16| {
            (0..n).try_for_each(|_| g.update(&Input { pads: [pad, 0, 0, 0], keys: (pad != 0).then_some((0, Key::Button(2))).into_iter().collect(), ..Input::default() }))
        };
        tick(&mut g, 131, 0)?;
        tick(&mut g, 1, 4)?;
        tick(&mut g, 4 * 480 + 500, 0)?;
        assert!(g.naming() && g.cinema.is_some(), "the last picture waits for the name");
        tick(&mut g, 1, 256)?;
        assert_eq!(g.records.best(List::Arcade, 0).unwrap().name, "A");
        tick(&mut g, 243 + 200, 0)?;
        assert!(g.entry.is_none() && g.cinema.is_none());
        tick(&mut g, 2, 0)?;
        assert!(matches!(g.cut, Some(Cut { shot: Shot::End, .. })));
        tick(&mut g, 480, 0)?;
        assert!(matches!(g.cut, Some(Cut { shot: Shot::Ranking(24), .. })));
        g.cut.as_mut().unwrap().tick = 60;
        g.choose(0, Key::Start);
        assert!(g.screen == Screen::Title && g.fight.is_none());
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn time_attack_and_survival_records_persist_separately() -> Result<()> {
        engine();
        let mut g = game(Mode::TimeAttack)?;
        g.choose(0, Key::Start);
        load(&mut g)?;
        for stage in 0..8 {
            assert_eq!(g.series.cleared, stage);
            g.series.elapsed += 77;
            result(&mut g, 0, 100);
            g.fight.as_mut().unwrap().finished = 0;
            g.update_record();
            assert_eq!(g.new_record, stage == 7);
            g.fight.as_mut().unwrap().finished = 31;
            if stage < 7 {
                assert!(g.choose(0, Key::Start));
                load(&mut g)?;
            }
        }
        assert_eq!(g.records.course(0, 8)[7], 616);
        let mut g = game(Mode::Survival)?;
        g.choose(0, Key::Start);
        load(&mut g)?;
        for n in 1..=4 {
            result(&mut g, 0, 33);
            g.fight.as_mut().unwrap().finished = 0;
            g.update_record();
            // (three wins are there from the start)
            assert_eq!(g.records.best(List::Survival, 0).map(|r| r.count), (n >= 3).then_some(n));
            g.fight.as_mut().unwrap().finished = 31;
            assert!(g.choose(0, Key::Start));
            load(&mut g)?;
            assert_eq!(g.fight.as_ref().unwrap().actors[0].life, 33 + (rules::route::survival_heal(n, 1.) * LIFE as f32) as i32);
        }
        result(&mut g, 1, LIFE);
        assert!(!g.choose(0, Key::Start));
        // The result at Mitsurugi's castle, GAME OVER, the ranking and the title screen.
        assert!(matches!(g.cut, Some(Cut { shot: Shot::Result, .. })) && g.naming());
        assert_eq!((STAGES[g.stage], g.series.beaten.len()), (76, 4));
        g.entry = None;
        for next in [Shot::Parting(60), Shot::Ranking(24)] {
            g.cut.as_mut().unwrap().tick += 60;
            assert!(!g.choose(0, Key::Start));
            assert_eq!(g.cut.unwrap().shot, next);
        }
        g.cut.as_mut().unwrap().tick = 60;
        g.choose(0, Key::Start);
        assert!(g.screen == Screen::Title && g.fight.is_none());
        let records = records::Records::load();
        assert_eq!(records.best(List::Standard, 0).map(|r| r.ticks), Some(616));
        assert_eq!(records.best(List::Survival, 0).map(|r| r.count), Some(4));
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn extra_modes_let_a_weapon_be_chosen_and_are_won() -> Result<()> {
        let mut g = game(Mode::Survival)?;
        g.unlock_all = false;
        g.campaign.profile = Default::default();
        assert!(g.shows().extras.is_empty() && !g.opened(Mode::Survival, EXTRA));
        // Five runs open Extra Survival, and one with twenty wins its Death Match.
        for _ in 0..5 {
            g.records.ran(List::Survival, false);
        }
        assert_eq!(g.shows().extras, [(Mode::Survival, EXTRA)]);
        g.announce();
        assert!(g.notices.is_some());
        g.tick += 100;
        assert!(g.read_notice(true) && g.notices.is_none() && !g.read_notice(true));
        g.announce();
        assert!(g.notices.is_none(), "told once");
        g.records.enter(List::ExtraSurvival, 0, Run { ticks: 9, count: 20, name: String::new() });
        assert!(g.opened(Mode::Survival, EXTRA + 1) && !g.opened(Mode::Survival, EXTRA + 2));
        g.variant = EXTRA + 1;
        g.begin_mode();
        g.pick(0, 8);
        assert!(!g.choose(0, Key::Button(2)) && g.arming[0] && !g.ready[0]);
        // One's own first weapon only, until others are won.
        g.choose(0, Key::Right);
        assert_eq!(g.arms[0], 0);
        for id in 0..=16 {
            g.campaign.profile.complete(id, 0, 0);
        }
        g.campaign.profile.restore_prizes(&g.campaign.book);
        while g.arms[0] != 4 {
            g.choose(0, Key::Right);
        }
        g.choose(0, Key::Button(3));
        assert!(!g.arming[0]);
        g.choose(0, Key::Button(2));
        assert_eq!(g.arms[0], 0);
        while g.arms[0] != 4 {
            g.choose(0, Key::Right);
        }
        assert!(g.choose(0, Key::Button(2)) && g.ready == [true; 2]);
        load(&mut g)?;
        let fight = g.fight.as_ref().unwrap();
        assert!(fight.sudden && g.series.teams[0][0].arms == 4 && fight.actors[0].style.weapon == 4);
        assert_eq!(g.series.stages, u32::MAX);
        // Those of matches of two have no place here, and the reel only what was won.
        g.unlock_all = true;
        assert!(g.available(20) && !g.selectable(20) && g.on_reel(11));
        g.variant = 0;
        assert!(!g.on_reel(11));
        Ok(())
    }
}
