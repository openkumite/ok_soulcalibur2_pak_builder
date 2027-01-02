//! OpenKumite's own ways to play: two against two and free for all, at this computer or online, and one against one
//! online. The setup, the table, the match and its result; who sits where and the network are `ok_pak_party`'s.
use super::{
    board::{Board, GOLDEN, MIDDLE, SMALL, TITLE},
    hud::{self, Match, SEAT_COLOURS},
    keep, menu, pad,
    performance::Cut,
    roster::{GRID, RANDOM},
    saved, soundtrack, view, voices, Play, Screen, PROFILES,
};
use crate::rules::{
    self,
    melee::{Melee, Rule},
    Action, Fight, Impact, STAGES,
};
use anyhow::{Context, Result};
use kumite_sdk::{
    ui::{Color32 as C, Painter},
    Input, Key,
};
use ok_pak_common::input::Pad;
use ok_pak_party::{Asked, Grid, Mode, Net, Play as How, Room, Row, Setup, Table, DECIDED, LEVELS, SEATS};
use serde::{Deserialize, Serialize};

/// Ticks after a match's end before it is told: past what a rollback can still change.
const SETTLED: u32 = 20;
/// Ticks a guest waits for the host's word after a match broke off.
const LOST: u32 = 300;
/// R3 among the buttons of the on-screen pad, which the engine gives as TARGET.
const R3: u16 = 1 << 11;
/// The table's fighters in two rows, in Character Select's order.
const COLUMNS: usize = 12;
const FIGHTERS: usize = GRID.len() - 1;

fn cell(at: usize) -> usize {
    GRID.iter().copied().filter(|&f| f != RANDOM).nth(at).unwrap_or(0)
}
fn step(slot: usize, x: i32, y: i32) -> usize {
    let at = (0..FIGHTERS).find(|&i| cell(i) == slot).unwrap_or(0);
    let (row, column) = (at / COLUMNS, at % COLUMNS);
    let row = if y == 0 { row } else { 1 - row };
    let wide = if row == 0 { COLUMNS } else { FIGHTERS - COLUMNS };
    cell(row * COLUMNS + (column.min(wide - 1) as i32 + x).rem_euclid(wide as i32) as usize)
}
/// (a fighter's slot is its number)
const TABLE: Grid = Grid { slots: 24, step };

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Names {
    name: String,
    server: String,
}

#[derive(Clone)]
enum Game {
    Two(Box<Fight>),
    Four(Box<Melee>),
}
impl Game {
    fn step(&mut self, pads: [Pad; SEATS]) {
        match self {
            Self::Two(f) => f.step([pads[0], pads[1]]),
            Self::Four(m) => m.step(pads),
        }
    }
    fn hash(&self) -> u64 {
        match self {
            Self::Two(f) => f.checksum(0),
            Self::Four(m) => m.checksum(0),
        }
    }
    /// The match is decided and its last blow seen.
    fn over(&self) -> bool {
        match self {
            Self::Two(f) => f.match_over() && f.finished > rules::HOLD,
            Self::Four(m) => m.over().is_some(),
        }
    }
    fn actors(&self) -> (&[rules::Actor], &[Option<Impact>], usize) {
        match self {
            Self::Two(f) => (&f.actors, &f.impacts, f.time),
            Self::Four(m) => (&m.actors, &m.impacts, m.time),
        }
    }
    /// The winning team (of a duel the seat).
    fn winner(&self) -> Option<usize> {
        match self {
            Self::Two(f) => f.result.filter(|&w| w < 2),
            Self::Four(m) => m.over(),
        }
    }
}

struct Bout {
    game: Game,
    scene: view::Scene,
    voices: Vec<voices::Bank>,
    net: Option<Net<Game>>,
    /// Ticks since the match's end.
    over: u32,
    /// The winner's scene, and the fight of which it is.
    cut: Option<(Cut, Box<Fight>)>,
}

pub(super) struct Party {
    setup: Setup,
    /// This computer's own table; online the room has it.
    table: Option<Table>,
    room: Option<Room>,
    /// This computer's matches so far, and the one loaded or loading.
    matches: u32,
    running: Option<u32>,
    bout: Option<Bout>,
    /// Ticks since everyone decided.
    decided: u32,
    /// The window in a match and after it: the chosen row.
    window: Option<usize>,
    /// The command line's arena, and that the computer plays every seat.
    arena: Option<usize>,
    demo: bool,
}

fn random() -> u32 {
    (kumite_sdk::random() >> 32) as u32
}

impl Party {
    fn table(&self) -> Option<&Table> {
        self.room.as_ref().map_or(self.table.as_ref(), |r| r.table.as_ref())
    }
    fn matches(&self) -> u32 {
        self.room.as_ref().map_or(self.matches, Room::matches)
    }
    /// This computer decides what is played.
    fn host(&self) -> bool {
        self.room.as_ref().is_none_or(Room::host)
    }
    fn play(&mut self, seed: Option<u32>) {
        if let Some(room) = &mut self.room {
            room.play(seed);
        } else if let Some(t) = &mut self.table {
            if seed.is_some() {
                t.playing = seed;
                self.matches += 1;
            } else {
                t.again();
            }
        }
    }
    /// The winner has been seen, too.
    fn told(&self) -> bool {
        self.bout.as_ref().is_some_and(|b| b.cut.as_ref().is_some_and(|(cut, f)| cut.holding(f)))
    }
    /// The rows of the window: what each does is `Play::window_key`'s.
    fn rows(&self) -> &'static [&'static str] {
        match (self.told(), self.host()) {
            (true, true) => &["REMATCH", "CHARACTER SELECT", "MODE SELECT"],
            (true, false) => &[],
            (false, true) => &["CONTINUE", "CHARACTER SELECT", "MODE SELECT"],
            (false, false) => &["CONTINUE", "MODE SELECT"],
        }
    }
}

impl Play {
    /// The setup's screen. `args`: what the command line set.
    pub(super) fn open_party(&mut self, play: How, mode: Mode, args: &[String]) {
        let opt = |key: &str| args.windows(2).find(|p| p[0] == key).map(|p| p[1].clone());
        let names: Names = saved("online");
        let first = |given: Option<String>, saved: String, other: String| given.unwrap_or(if saved.is_empty() { other } else { saved });
        let preferred = kumite_sdk::preferences().server;
        let server = if preferred.is_empty() { kumite_net::online::DEFAULT_SIGNAL.into() } else { preferred };
        let mut setup = Setup::new(&first(opt("--name"), names.name, String::new()), &first(opt("--signal"), names.server, server), random);
        (setup.play, setup.mode) = (play, mode);
        let party = Party { setup, table: None, room: None, matches: 0, running: None, bout: None, decided: 0, window: None, arena: None, demo: false };
        self.party = Some(Box::new(party));
        self.screen = Screen::Mode;
    }

    /// `--online host|join --room CODE [--mode duel|teams|free]`: into the room. `--four teams|free`: a match at once.
    pub(super) fn party_args(&mut self, args: &[String]) -> Result<()> {
        let opt = |key: &str| args.windows(2).find(|p| p[0] == key).map(|p| p[1].as_str());
        let mode = |name: &str| {
            Ok(match name {
                "duel" => Mode::Duel,
                "teams" => Mode::Teams,
                "free" => Mode::Free,
                _ => anyhow::bail!("expected duel, teams or free"),
            })
        };
        if let Some(how) = opt("--online") {
            let play = match how {
                "host" => How::Host,
                "join" => How::Join,
                _ => anyhow::bail!("--online expects host or join"),
            };
            self.open_party(play, mode(opt("--mode").unwrap_or("duel"))?, args);
            let Some(mut party) = self.party.take() else { return Ok(()) };
            party.setup.room = opt("--room").context("--online needs --room CODE")?.to_uppercase();
            self.gather(&mut party)?;
            self.party = Some(party);
        } else if let Some(four) = opt("--four") {
            let mode = mode(four)?;
            anyhow::ensure!(mode != Mode::Duel, "--four expects teams or free");
            self.open_party(How::Here, mode, args);
            let Some(mut party) = self.party.take() else { return Ok(()) };
            self.gather(&mut party)?;
            party.demo = args.iter().any(|a| a == "--cpu-demo");
            party.arena = self.fixed_stage.then_some(STAGES[self.stage]);
            if let Some(t) = &mut party.table {
                for (seat, key) in [(0, "--p1"), (2, "--p2")] {
                    if opt(key).is_some() {
                        t.seats[seat].slot = self.picks[seat / 2];
                    }
                }
                t.seats[0].ready = true;
            }
            party.play(Some(random() >> 1));
            self.party = Some(party);
        }
        Ok(())
    }

    /// The setup's Start: to the table here, or into the room.
    fn gather(&mut self, party: &mut Party) -> Result<()> {
        let s = &party.setup;
        let closed = (0..TABLE.slots).filter(|&f| !GRID.contains(&f) || !self.available(f)).collect();
        let table = (s.play != How::Join).then(|| Table::new(s.mode, s.level, &TABLE, closed, random));
        if s.play == How::Here {
            party.table = table;
            if let Some(t) = &mut party.table {
                t.sit(1, "1P");
            }
            return Ok(());
        }
        keep("online", &Names { name: s.name.clone(), server: s.server.clone() });
        let mut link = kumite_net::online::room_link(&s.server, &s.room, &s.name, 1, s.play == How::Host);
        // (18 and 19 have no style of their own: they fight with the others')
        // (fights stay alike only on the same disc's files and the same rules)
        let all: Vec<usize> = (0..FIGHTERS).map(cell).collect();
        link.assets = format!("{:016x}", super::assets_hash(&self.root, "party", None, &all, all.iter().copied().filter(|f| !matches!(f, 18 | 19)).collect())?);
        link.build = concat!("soulcalibur2 ", env!("CARGO_PKG_VERSION")).into();
        party.room = Some(Room::new(link, TABLE, table));
        Ok(())
    }

    pub(super) fn party_tick(&mut self, input: &Input) -> Result<()> {
        let Some(mut party) = self.party.take() else { return Ok(()) };
        self.tick = self.tick.wrapping_add(1);
        let was = (party.running, party.window.is_some(), party.table().is_some());
        if self.party_frame(&mut party, input)? {
            // (what is held in one screen is not for the next)
            if was != (party.running, party.window.is_some(), party.table().is_some()) {
                kumite_sdk::release_keys();
            }
            self.screen = match (party.running, party.table()) {
                (Some(_), _) => Screen::Fight,
                (_, Some(_)) => Screen::Roster,
                _ => Screen::Mode,
            };
            let playing = party.running.is_some() && party.window.is_none();
            kumite_sdk::share_keyboard(party.room.is_none() && party.table.is_some());
            kumite_sdk::duck(!playing && party.running.is_some() && !party.told());
            self.track.update(&self.root, if party.running.is_some() { soundtrack::battle(STAGES[self.stage], None, false) } else { usize::from(party.table().is_some()) + 1 });
            self.party = Some(party);
        } else {
            voices::quiet();
            kumite_sdk::typing(false);
            kumite_sdk::share_keyboard(false);
            kumite_sdk::release_keys();
            self.screen = Screen::Mode;
        }
        self.sound();
        Ok(())
    }

    /// False: back to Mode Select.
    fn party_frame(&mut self, party: &mut Party, input: &Input) -> Result<bool> {
        if let Some(Err(why)) = party.room.as_mut().map(Room::poll) {
            leave_room(party, why);
        }
        let playing = party.table().is_some_and(|t| t.playing.is_some());
        if !playing {
            drop_match(party);
            if party.table().is_some() || party.room.is_some() {
                self.table_keys(party, input);
                return Ok(true);
            }
            return self.setup_keys(party, input);
        }
        if party.running != Some(party.matches()) {
            drop_match(party);
            party.running = Some(party.matches());
            // (the next tick loads it, and this one's picture says so)
            return Ok(true);
        }
        if party.bout.is_none() {
            self.load_bout(party)?;
            target_button(party.bout.as_ref().is_some_and(|b| matches!(b.game, Game::Four(_))));
        }
        self.bout_tick(party, input)
    }

    fn load_bout(&mut self, party: &mut Party) -> Result<()> {
        let Some(t) = party.table() else { return Ok(()) };
        let stage = party.arena.unwrap_or_else(|| menu::any_arena(t.playing.unwrap_or_default() as usize));
        self.stage = STAGES.iter().position(|&s| s == stage).unwrap_or_default();
        let slots: Vec<usize> = t.seats.iter().map(|s| s.slot).collect();
        let game = if let Ok(picks) = <[usize; SEATS]>::try_from(slots.as_slice()) {
            let rule = if t.mode == Mode::Teams { Rule::Teams } else { Rule::Free };
            let cpu = std::array::from_fn(|i| party.demo || t.seats[i].owner.is_none());
            let mut melee = Melee::new(&self.root, picks, stage, rule, cpu, PROFILES[t.level])?;
            melee.chance(t.playing.unwrap_or_default());
            Game::Four(Box::new(melee))
        } else {
            let mut fight = Fight::on_stage(&self.root, [slots[0], slots[1]], stage)?;
            (fight.call, fight.opening) = (true, rules::CALL);
            Game::Two(Box::new(fight))
        };
        // (several of one fighter by their costumes)
        let outfits: Vec<usize> = (0..slots.len()).map(|i| slots[..i].iter().filter(|&&s| s == slots[i]).count() % super::costume_count(&self.root, slots[i])).collect();
        let r = super::Sdk::default();
        let arena = view::Preview::load(&self.root, &r, stage, self.polished)?;
        let scene = view::Scene::load(&self.root, &r, arena, game.actors().0, &outfits)?;
        let voices = slots.iter().map(|&slot| voices::Bank::read(&self.root, slot)).collect();
        self.announcer.reset();
        let net = party.room.as_mut().map(Room::session).transpose()?;
        party.bout = Some(Bout { game, scene, voices, net, over: 0, cut: None });
        Ok(())
    }

    fn setup_keys(&mut self, party: &mut Party, input: &Input) -> Result<bool> {
        input.text.chars().for_each(|c| party.setup.typed(c));
        for &(_, key) in &input.keys {
            self.cue = Some(0);
            match party.setup.key(swapped(key)) {
                Asked::Nothing => {}
                Asked::Leave => return Ok(false),
                Asked::Start => {
                    self.gather(party)?;
                    break;
                }
            }
        }
        kumite_sdk::typing(party.setup.edit.is_some());
        Ok(true)
    }

    fn table_keys(&mut self, party: &mut Party, input: &Input) {
        for &(side, key) in &input.keys {
            self.cue = Some(0);
            let owner = party.room.as_ref().map_or(u64::from(side) + 1, Room::me);
            let ready = |party: &Party| party.table().and_then(|t| t.seats.iter().find(|s| s.owner == Some(owner) && s.ready)).map(|s| s.slot);
            let before = ready(party);
            if let Some(room) = &mut party.room {
                if key == Key::Back {
                    leave_room(party, String::new());
                    return;
                }
                room.key(swapped(key));
            } else if let Some(t) = &mut party.table {
                match (t.seat_of(owner), key) {
                    // (the first player's: back to the setup)
                    (Some(_), Key::Back) if side == 0 => {
                        party.table = None;
                        return;
                    }
                    (Some(_), Key::Back) => t.leave(owner),
                    (Some(_), key) => {
                        t.key(owner, swapped(key), &TABLE);
                    }
                    (None, Key::Start | Key::Button(_)) => {
                        t.sit(owner, &format!("{owner}P"));
                    }
                    _ => {}
                }
            }
            if let Some(slot) = ready(party).filter(|_| before.is_none()) {
                self.name = voices::name(&self.root, slot, usize::from(side.min(1)));
            }
        }
        let least = if party.room.is_some() { 2 } else { 1 };
        party.decided = if party.table().is_some_and(|t| t.decided(least)) { party.decided + 1 } else { 0 };
        if party.decided == DECIDED && party.host() {
            party.decided = 0;
            party.play(Some(random() >> 1));
        }
    }

    /// A key of the window. Some(false): back to Mode Select; None: it is open still.
    fn window_key(&mut self, party: &mut Party, key: Key) -> Option<bool> {
        let rows = party.rows();
        let row = party.window.unwrap_or_default();
        if rows.is_empty() {
            return menu::backs(key).then_some(false);
        }
        party.window = Some(menu::moved(row, rows.len(), key));
        let chosen = if menu::confirms(key) {
            rows[row]
        } else if menu::backs(key) && !party.told() {
            "CONTINUE"
        } else {
            return None;
        };
        party.window = None;
        match chosen {
            "REMATCH" => party.play(Some(random() >> 1)),
            "CHARACTER SELECT" => party.play(None),
            "MODE SELECT" => return Some(false),
            _ => {}
        }
        Some(true)
    }

    fn bout_tick(&mut self, party: &mut Party, input: &Input) -> Result<bool> {
        for &(_, key) in &input.keys {
            if party.window.is_some() {
                self.cue = Some(0);
                if let Some(stays) = self.window_key(party, key) {
                    return Ok(stays);
                }
            } else if let Some((cut, fight)) = party.bout.as_mut().and_then(|b| b.cut.as_mut()) {
                if menu::confirms(key) {
                    cut.tick = cut.duration(fight) - 1;
                }
            } else if matches!(key, Key::Start | Key::Back) {
                party.window = Some(0);
            }
        }
        if party.told() || input.blurred && party.room.is_none() {
            party.window.get_or_insert(0);
        }
        let still = party.window.is_some();
        let loading = party.room.as_ref().is_some_and(|r| !r.all_loaded());
        let owners: Vec<Option<u64>> = party.table().map(|t| t.seats.iter().map(|s| s.owner).collect()).unwrap_or_default();
        let humans: Vec<usize> = (0..owners.len()).filter(|&i| owners[i].is_some()).collect();
        let Some(bout) = &mut party.bout else { return Ok(true) };
        let many = matches!(bout.game, Game::Four(_));
        if let Some((cut, fight)) = &mut bout.cut {
            voices::Bank::cut(&bout.voices, *cut, fight);
            if cut.tick == 24 {
                self.name = voices::name(&self.root, fight.actors[winning(*cut)].slot, winning(*cut));
            }
            if cut.tick == 74
                && let Some(pcm) = self.announcer.outcome(None)
            {
                kumite_sdk::voice(5, &pcm);
            }
            *cut = cut.step(fight).unwrap_or(*cut);
            return Ok(true);
        }
        // (no other match has anyone else to turn to)
        let aim = |i: usize| if many && input.pads[i] & kumite_sdk::button::TARGET != 0 { ok_pak_common::input::TARGET } else { 0 };
        let mine = |i: usize| {
            if still {
                return Pad::default();
            }
            let p = pad(input.pads[i]);
            Pad { start: false, buttons: p.buttons | aim(i), ..p }
        };
        let before: Vec<(Action, usize)> = bout.game.actors().0.iter().map(|a| (a.action, a.frame)).collect();
        let mut pending = 0;
        if let Some(net) = &mut bout.net {
            net.0.peers_loading = loading;
            let asked = net.0.tick(&[mine(0)]);
            if asked.is_empty() {
                if net.0.gone.is_some_and(|n| n > LOST) {
                    let why = net.0.status.clone();
                    if party.host() {
                        party.play(None);
                    } else {
                        leave_room(party, why);
                    }
                }
                return Ok(true);
            }
            pending = SETTLED as usize;
            net.run(&mut bout.game, asked, Game::hash, |game, pads| {
                if !game.over() {
                    let mut all = [Pad::default(); SEATS];
                    humans.iter().zip(pads).for_each(|(&seat, &pad)| all[seat] = pad);
                    game.step(all);
                }
            });
        } else if still {
            // (at this computer the window stops the match)
            return Ok(true);
        } else {
            bout.game.step(std::array::from_fn(|i| owners.get(i).copied().flatten().map_or_else(Pad::default, |o| mine(o as usize - 1))));
        }
        let pcm = match &bout.game {
            Game::Two(f) => self.announcer.call(f, pending),
            Game::Four(m) => self.announcer.call_four(m, pending),
        };
        if let Some(pcm) = pcm {
            kumite_sdk::voice(5, &pcm);
        }
        let (actors, impacts, time) = bout.game.actors();
        for (i, prev) in before.into_iter().enumerate() {
            // (4 and 5 are the announcer's)
            bout.voices[i].battle(i, &actors[i], impacts[i].as_ref(), time, prev);
        }
        if let Some(cue) = impacts.iter().flatten().filter(|hit| hit.age == 0).map(|hit| voices::effect_index(hit, time)).max() {
            self.cue = Some(cue);
        }
        bout.over = if bout.game.over() { bout.over + 1 } else { 0 };
        if bout.over > if bout.net.is_some() { SETTLED } else { 0 } {
            let (seat, fight) = match &bout.game {
                Game::Two(f) => (f.result.filter(|&w| w < 2).unwrap_or(0), f.clone()),
                Game::Four(m) => {
                    let Some((i, fight)) = m.winner() else { return Ok(true) };
                    bout.scene.first(i);
                    bout.voices.swap(0, i);
                    (0, Box::new(fight))
                }
            };
            bout.cut = Some((Cut::winner(seat, self.tick), fight));
        }
        Ok(true)
    }

    pub(super) fn draw_party(&mut self, size: [f32; 2]) -> Result<()> {
        let r = super::Sdk { aspect: size[0] / size[1] };
        let p = Painter::new(size);
        let Some(mut party) = self.party.take() else { return Ok(()) };
        let drawn = self.paint_party(&mut party, &r, &p);
        p.show();
        kumite_sdk::scene::show(drawn?);
        self.party = Some(party);
        Ok(())
    }

    fn paint_party(&mut self, party: &mut Party, r: &super::Sdk, p: &Painter) -> Result<Option<kumite_sdk::scene::Scene>> {
        let Some(table) = party.table().cloned() else {
            let waiting = party.room.as_ref().map(Room::meeting);
            setup(&mut Board::new(p, &mut self.art, &self.root), &party.setup, waiting, self.tick)?;
            return Ok(None);
        };
        if table.playing.is_none() {
            let me = party.room.as_ref().map(|r| (r.me(), party.setup.room.as_str()));
            self::table(&mut Board::new(p, &mut self.art, &self.root), &table, me, &self.names, self.tick)?;
            return Ok(None);
        }
        let names: [String; SEATS] = std::array::from_fn(|i| if i < table.seats.len() { table.name(i) } else { String::new() });
        let (told, rows, host) = (party.told(), party.rows(), party.host());
        let me = party.room.as_ref().map(Room::me);
        let aims = |i: usize| table.seats.get(i).is_some_and(|s| s.owner.is_some() && (me.is_none() || s.owner == me));
        let Some(bout) = &mut party.bout else {
            p.rect_filled(p.screen, 0., C::BLACK);
            Board::new(p, &mut self.art, &self.root).text(MIDDLE, 0, [320., 214.], 1., C::WHITE, "LOADING");
            return Ok(None);
        };
        let camera = match (&bout.cut, &bout.game) {
            (Some((cut, fight)), _) => {
                let speech = voices::Bank::speech(&bout.voices, *cut, fight);
                bout.scene.prepare(r, fight, Some(*cut), None, speech)?
            }
            (None, Game::Two(fight)) => bout.scene.prepare(r, fight, None, None, 0.)?,
            (None, Game::Four(melee)) => {
                let camera = bout.scene.prepare_four(r, melee)?;
                hud::matched(p, &mut self.art, &self.root, &Match::Four(melee, &names, &bout.scene.heads, std::array::from_fn(aims)))?;
                camera
            }
        };
        if let (None, Game::Two(fight)) = (&bout.cut, &bout.game) {
            hud::matched(p, &mut self.art, &self.root, &Match::Two(fight))?;
        }
        let mut b = Board::new(p, &mut self.art, &self.root);
        let [beyond, above] = b.beyond();
        if bout.cut.is_none() && table.mode == Mode::Duel {
            for (i, across, x) in [(0, -1, 12. - beyond), (1, 1, 628. + beyond)] {
                b.text(SMALL, across, [x, 8. - above], 1., SEAT_COLOURS[i * 2], &names[i]);
            }
        }
        if let Some(net) = &bout.net {
            b.text(SMALL, 1, [632. + beyond, 428. + above], 0.8, C::from_gray(200), &net.0.status);
        }
        let result = table.result(bout.game.winner(), &self.names);
        if bout.cut.is_some() && !told {
            title(&b, 340., &result);
        }
        if let Some(row) = party.window {
            window(&mut b, if told { &result } else { "PAUSE" }, rows, row, host, self.tick);
        }
        Ok(Some(bout.scene.draw(camera)))
    }
}

/// The seat whose victory it is.
fn winning(cut: Cut) -> usize {
    if let super::Shot::Victory(i) = cut.shot {
        i
    } else {
        0
    }
}
/// The game's menu buttons (cross decides, triangle and circle take back) as `ok_pak_party` has them; square changes seats.
fn swapped(key: Key) -> Key {
    match key {
        Key::Button(1 | 3) => Key::Button(0),
        Key::Button(0) => Key::Button(3),
        key => key,
    }
}
fn drop_match(party: &mut Party) {
    if party.running.take().is_some() {
        voices::quiet();
        target_button(false);
    }
    (party.bout, party.window) = (None, None);
}
/// The on-screen pad's TARGET, there only among four; on a gamepad it is R3.
fn target_button(on: bool) {
    let button = kumite_sdk::TouchButton { place: kumite_sdk::TouchPlace::BottomLeft, label: "TARGET".into(), buttons: R3 };
    kumite_sdk::touch_pad(on.then_some(button).into_iter().collect());
}
fn leave_room(party: &mut Party, why: String) {
    party.room = None;
    drop_match(party);
    party.setup.note = why;
}

fn title(b: &Board<'_>, y: f32, text: &str) {
    let scale = (560. / b.width(TITLE, 1., text)).min(0.8);
    b.write(0, [320., y], super::board::Style { face: TITLE, scale: [scale; 2], ink: GOLDEN, color: C::WHITE, add: false }, text);
}
const GOLD: C = C::from_rgb(255, 226, 110);
const GREY: C = C::from_gray(176);

fn window(b: &mut Board<'_>, heading: &str, rows: &[&str], row: usize, host: bool, tick: usize) {
    b.window([140., 150., 500., 316.]);
    let scale = (330. / b.width(MIDDLE, 1., heading)).min(1.);
    b.text(MIDDLE, 0, [320., 164.], scale, GOLD, heading);
    if rows.is_empty() {
        b.text(MIDDLE, 0, [320., 220.], 1., C::WHITE, "WAITING FOR THE HOST");
        b.text(SMALL, 0, [320., 280.], 1., GREY, "BACK: MODE SELECT");
        return;
    }
    for (i, name) in rows.iter().enumerate() {
        let y = 206. + 32. * i as f32;
        if i == row {
            menu::shine(b, [146., y - 2., 494., y + 24.], tick as f32, C::from_rgb(0xc8, 0xcc, 0xd4));
        }
        b.text(MIDDLE, 0, [320., y], 1., if i == row { GOLD } else { C::WHITE }, name);
    }
    debug_assert!(host || rows.len() < 3);
}

fn setup(b: &mut Board<'_>, s: &Setup, waiting: Option<&str>, tick: usize) -> Result<()> {
    menu::clouds(b, tick)?;
    menu::head(b, 0.)?;
    b.text(MIDDLE, 0, [320., 25.], 1., C::WHITE, "4 PLAYERS / ONLINE");
    b.window([60., 96., 580., 352.]);
    if let Some(waiting) = waiting {
        title(b, 170., &format!("ROOM {}", s.room));
        b.text(MIDDLE, 0, [320., 232.], 1., C::WHITE, waiting);
        menu::foot(b, 392.);
        b.lines([20., 396.], 16., C::WHITE, if super::touch() { "BACK: leave" } else { "Esc or SELECT: leave" });
        return Ok(());
    }
    for (i, &row) in s.rows().iter().enumerate() {
        let (y, on) = (108. + 34. * i as f32, i == s.row);
        let (name, value) = match row {
            Row::Play => ("Play", ["At this Computer", "Host a Room", "Join a Room"][s.play as usize].to_owned()),
            Row::Mode => ("Mode", s.mode.name().to_owned()),
            Row::Level => ("Computer's Level", LEVELS[s.level].to_owned()),
            Row::Room => ("Room Code", s.room.clone()),
            Row::Name => ("Your Name", s.name.clone()),
            Row::Server => ("Server", s.server.clone()),
            Row::Start => ("", "START".to_owned()),
        };
        if on {
            menu::shine(b, [66., y - 2., 574., y + 26.], tick as f32, C::from_rgb(0xc8, 0xcc, 0xd4));
        }
        b.text(MIDDLE, -1, [76., y], 0.9, if on { GOLD } else { GREY }, name);
        // (the end of a long address; while it is edited, the part around the place)
        let edit = s.edit.filter(|_| on);
        let end = edit.map_or(value.len(), |e| (e + 1).clamp(34.min(value.len()), value.len()));
        let from = end.saturating_sub(34);
        let mut shown = value.get(from..end).unwrap_or(&value).to_owned();
        if let Some(edit) = edit.filter(|_| tick & 16 != 0) {
            shown.insert((edit - from).min(shown.len()), '_');
        }
        let (face, down) = if row == Row::Server { (SMALL, 4.) } else { (MIDDLE, 0.) };
        b.text(face, -1, [280., y + down], 1., C::WHITE, &shown);
    }
    let help = match (s.note.is_empty(), s.edit, s.now()) {
        (false, ..) => s.note.as_str(),
        (_, Some(_), _) if super::touch() => "UP and DOWN change a letter, triangle deletes it, START ends.",
        (_, Some(_), _) => "Type it, then Enter. With a pad UP and DOWN change a letter, triangle deletes it.",
        (.., Row::Room) if s.play == How::Host => "The others join with this code.",
        (.., Row::Mode) if s.mode != Mode::Duel => "The computer plays the seats nobody takes.",
        (.., Row::Server) => "All of a room need the same matchbox server.",
        _ => "LEFT and RIGHT change it.",
    };
    menu::foot(b, 392.);
    b.lines([20., 396.], 16., if s.note.is_empty() { C::WHITE } else { GOLD }, help);
    Ok(())
}

/// `me`: online, this computer's token and the room's code.
fn table(b: &mut Board<'_>, t: &Table, me: Option<(u64, &str)>, names: &[String], tick: usize) -> Result<()> {
    menu::clouds(b, tick)?;
    menu::head(b, 0.)?;
    let heading = me.map_or_else(|| t.mode.name().to_owned(), |(_, room)| format!("{}   ROOM {room}", t.mode.name()));
    b.text(MIDDLE, 0, [320., 25.], 1., C::WHITE, &heading);
    let n = t.seats.len();
    let colour = |i: usize| SEAT_COLOURS[if n == 2 { i * 2 } else { i }];
    let width = 624. / n as f32;
    for (i, seat) in t.seats.iter().enumerate() {
        let (x, right) = (10. + i as f32 * width, 6. + (i + 1) as f32 * width);
        let (c, middle) = (colour(i), (x + right) * 0.5);
        let outfit = t.seats[..i].iter().filter(|s| s.slot == seat.slot).count();
        b.fill([x, 82., right, 268.], C::from_black_alpha(150));
        b.fade([x, 268., right, 82.], false, c.gamma_multiply(0.35));
        // (the shapes of the select screen, lit in the seat's colour)
        b.image(ROSTER, menu::shape(seat.slot, outfit), [middle - 62., 84., middle + 62., 268.], [0., 0., 128., 190.], c.gamma_multiply(0.55))?;
        let tile = [middle - 40., 116., middle + 40., 196.];
        b.tile(menu::tile(seat.slot, outfit), tile, C::WHITE)?;
        b.tile(menu::FRAME, tile, C::WHITE)?;
        b.fill([x, 82., right, 85.], c);
        let (name_of, nobody) = (t.name(i), t.mode == Mode::Duel && seat.owner.is_none());
        b.text(MIDDLE, 0, [middle, 90.], 0.9, c, if nobody { "" } else { &name_of });
        let name = &names[seat.slot];
        b.name(0, [middle, 208.], b.fitting(seat.slot, name, 0.6, width - 16.), seat.slot, name);
        let status = match (seat.owner, seat.ready) {
            (None, _) if nobody => "WAITING",
            (None, _) => LEVELS[t.level],
            (_, true) => "READY",
            (Some(o), _) if me.is_some_and(|m| m.0 == o) => "YOU",
            _ => "CHOOSING",
        };
        b.text(SMALL, 0, [middle, 246.], 1., if seat.ready { GOLD } else { GREY }, status);
    }
    if t.mode == Mode::Teams {
        title(b, 150., "VS");
    }
    const SIZE: f32 = 51.;
    for at in 0..FIGHTERS {
        let fighter = cell(at);
        let (x, y) = (14. + SIZE * (at % COLUMNS) as f32 + if at < COLUMNS { 0. } else { SIZE * 0.5 }, 276. + (SIZE + 3.) * (at / COLUMNS) as f32);
        let place = [x + 2., y + 2., x + SIZE - 2., y + SIZE - 2.];
        let open = !t.closed.contains(&fighter);
        let chosen: Vec<usize> = (0..n).filter(|&i| t.seats[i].owner.is_some() && t.seats[i].slot == fighter).collect();
        b.tile(if open { menu::tile(fighter, 0) } else { menu::LOCKED }, place, if chosen.is_empty() { C::from_gray(130) } else { C::WHITE })?;
        b.tile(menu::FRAME, place, C::WHITE)?;
        for (k, &i) in chosen.iter().enumerate() {
            let c = if t.seats[i].ready || (tick / 16).is_multiple_of(2) { colour(i) } else { colour(i).gamma_multiply(0.5) };
            // (several on one: a ring in the other)
            let [l, top, r, low] = [place[0], place[1], place[2], place[3]];
            let d = 3. * k as f32 - 1.;
            for side in [[l + d, top + d, r - d, top + d + 3.], [l + d, low - d - 3., r - d, low - d], [l + d, top + d, l + d + 3., low - d], [r - d - 3., top + d, r - d, low - d]] {
                b.fill(side, c);
            }
            b.text(SMALL, 0, [l + 10. + 11. * k as f32, top + 2.], 1., c, &(i + 1).to_string());
        }
    }
    menu::foot(b, 392.);
    let hint = match me {
        _ if t.decided(if me.is_some() { 2 } else { 1 }) => "Here we go!",
        Some(_) if t.owners().len() < 2 => "Give the others the room's code.",
        None if t.owners().len() < n => "Others: press a button to join.",
        _ => "",
    };
    b.text(SMALL, -1, [20., 397.], 1., C::WHITE, hint);
    for (which, x, what) in [(2, 340., "Ready"), (0, 418., "Next Seat"), (1, 530., "Change")] {
        b.button(which, [x, 395.5]);
        b.text(SMALL, -1, [x + 21., 397.], 1., C::WHITE, what);
    }
    Ok(())
}
const ROSTER: usize = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fighter_of_the_table_is_reachable() {
        let mut found = vec![0];
        let mut i = 0;
        while i < found.len() {
            for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = step(found[i], x, y);
                assert_ne!(next, found[i]);
                if !found.contains(&next) {
                    found.push(next);
                }
            }
            i += 1;
        }
        // (one of the disc's fighters has no place on its select screen)
        found.sort_unstable();
        assert_eq!(found.len(), FIGHTERS);
    }
}
