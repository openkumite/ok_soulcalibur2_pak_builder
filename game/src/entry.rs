//! The name under a new record, chosen letter by letter in one line at the top while the ending goes on under it
//! (`0x1611d0`, `docs/soulcalibur2.md`).
use super::{
    board::{tone, Board, SMALL},
    records::{ordinal, List},
    Mode,
};
use kumite_sdk::ui::Color32 as C;

/// The letters in the order they are passed (`0x3f6e98`): a space first, and at last the one that takes a letter back
/// and the one that ends.
const WHEEL: [u8; 47] = *b"_ABCDEFGHIJKLMNOPQRSTUVWXYZ&!?.-:'1234567890\x05\x7f\x8f";
const BACK: usize = 45;
const END: usize = 46;
const LONGEST: usize = 10;
/// How long the record is announced, how long a second of the count is, and how long the name stays.
const CALL: usize = 129;
const SECOND: usize = 61;
const STAY: usize = 241;
const UP: u16 = 16;
const DOWN: u16 = 32;
const START: u16 = 256;
const CONFIRM: u16 = 1 | 4;
const SPACE: u16 = 2 | 8;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Call,
    Choose,
    Done,
}
#[derive(Clone)]
pub(super) struct Entry {
    pub list: List,
    pub fighter: usize,
    /// From 0.
    rank: usize,
    name: String,
    letter: usize,
    stage: Stage,
    tick: usize,
    held: u16,
    /// Until a held direction goes on.
    wait: usize,
}
impl Entry {
    pub fn new(list: List, fighter: usize, rank: usize) -> Self {
        Self { list, fighter, rank, name: String::new(), letter: 1, stage: Stage::Call, tick: 0, held: 0, wait: 0 }
    }
    pub fn over(&self) -> bool {
        self.stage == Stage::Done && self.tick >= STAY
    }
    fn left(&self) -> usize {
        (100 * SECOND - 1).saturating_sub(self.tick)
    }
    fn to(&mut self, stage: Stage) {
        (self.stage, self.tick) = (stage, 0);
    }
    /// One tick on. The name at the moment it is done; a blank one is the fighter's `own`.
    pub fn step(&mut self, pad: u16, own: &str) -> Option<&str> {
        let pressed = pad & !self.held;
        self.held = pad;
        self.tick += 1;
        match self.stage {
            Stage::Call if self.tick >= CALL => self.to(Stage::Choose),
            Stage::Choose => {
                self.turn(pad, pressed);
                let letter = if pressed & START != 0 || self.left() == 0 {
                    END
                } else if pressed & SPACE != 0 && self.name.len() < LONGEST {
                    0
                } else if pressed & (CONFIRM | SPACE) != 0 {
                    self.letter
                } else {
                    return None;
                };
                match letter {
                    BACK => _ = self.name.pop(),
                    END => {
                        if self.name.trim().is_empty() {
                            own.clone_into(&mut self.name);
                        }
                        self.to(Stage::Done);
                        return Some(&self.name);
                    }
                    _ => {
                        self.name.push(if letter == 0 { ' ' } else { char::from(WHEEL[letter]) });
                        self.letter = if self.name.len() < LONGEST { 1 } else { END };
                    }
                }
            }
            _ => {}
        }
        None
    }
    fn turn(&mut self, pad: u16, pressed: u16) {
        if pressed & (UP | DOWN) != 0 {
            self.wait = 16;
        } else if pad & (UP | DOWN) == 0 {
            return;
        } else if self.wait > 1 {
            self.wait -= 1;
            return;
        } else {
            self.wait = 6;
        }
        // (after the last letter only those that take it back or end)
        let lowest = if self.name.len() < LONGEST { 0 } else { BACK };
        let at = self.letter + usize::from(pad & UP != 0);
        self.letter = match pad & DOWN {
            0 if at > END => lowest,
            0 => at,
            _ if at <= lowest => END,
            _ => at - 1,
        };
    }
    pub fn paint(&self, b: &Board<'_>) {
        const MIDDLE: f32 = 139.;
        const Y: f32 = 6.;
        let lit = self.tick & 16 != 0;
        if self.stage == Stage::Call {
            let what = match (self.tick / 32) % 4 {
                0 => return,
                1 => "ENTER YOUR NAME",
                _ => match self.list.mode() {
                    Mode::Arcade => "ARCADE RANK IN",
                    Mode::Survival => "SURVIVAL RANK IN",
                    Mode::Team => "TEAM BATTLE RANK IN",
                    _ => "TIME ATTACK RANK IN",
                },
            };
            if lit {
                b.text(SMALL, 0, [MIDDLE, Y], 1., if self.tick & 2 == 0 { tone(0x80, 0x80, 0, 0x80) } else { tone(0, 0x80, 0x80, 0x80) }, what);
            }
            return;
        }
        // Nineteen cells: the rank, the name from the sixth, and the count in the last two.
        let write = |cell: usize, y: f32, color: C, text: &[u8]| {
            for (i, &c) in text.iter().enumerate() {
                b.cell(SMALL, [MIDDLE - 133. + 14. * (cell + i) as f32, y], 1., color, c);
            }
        };
        if self.stage == Stage::Choose || lit {
            write(0, Y, tone(0, 0x80, 0, 0x80), format!("{:>4}", ordinal(self.rank + 1).to_uppercase()).as_bytes());
            write(5, Y, C::WHITE, self.name.as_bytes());
        }
        if self.stage == Stage::Choose {
            let color = if self.tick & 2 == 0 { tone(0x80, 0, 0, 0x80) } else { C::WHITE };
            write(5 + self.name.len(), Y, color, &WHEEL[self.letter..=self.letter]);
            write(17, Y, C::WHITE, format!("{:02}", self.left() / SECOND).as_bytes());
        }
        write(5, Y + 2., C::WHITE, &[b'_'; LONGEST]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at_the_letters() -> Entry {
        let mut e = Entry::new(List::Arcade, 14, 0);
        (0..CALL).for_each(|_| assert_eq!(e.step(CONFIRM, "TALIM"), None));
        e.step(0, "TALIM");
        e
    }
    fn press(e: &mut Entry, pads: &[u16]) -> Option<String> {
        pads.iter().fold(None, |done, &p| {
            let now = e.step(p, "TALIM").map(str::to_owned);
            e.step(0, "TALIM");
            done.or(now)
        })
    }
    #[test]
    fn a_name_is_chosen_letter_by_letter() {
        // As in the original: up twice is C; down three times from A is what takes it back.
        let mut e = at_the_letters();
        press(&mut e, &[UP, UP, 4]);
        assert_eq!((e.name.as_str(), e.letter), ("C", 1));
        press(&mut e, &[DOWN, DOWN, DOWN]);
        assert_eq!(e.letter, BACK);
        press(&mut e, &[4, 2]);
        assert_eq!((e.name.as_str(), e.letter), (" ", 1));
        assert_eq!(press(&mut e, &[UP, 4, DOWN, DOWN, 4]).unwrap(), " B");
        // A blank one is the fighter's.
        assert_eq!(press(&mut at_the_letters(), &[2, 2, START]).unwrap(), "TALIM");
    }
    #[test]
    fn a_full_name_can_only_be_taken_back_or_ended_and_time_ends_it() {
        let mut e = at_the_letters();
        press(&mut e, &[4; 10]);
        assert_eq!((e.name.len(), e.letter), (10, END));
        press(&mut e, &[UP]);
        assert_eq!(e.letter, BACK);
        press(&mut e, &[DOWN]);
        assert_eq!(e.letter, END);
        press(&mut e, &[UP, 4]);
        assert_eq!(e.name, "A".repeat(9));
        let mut e = at_the_letters();
        (0..16).for_each(|_| _ = e.step(UP, ""));
        assert_eq!(e.letter, 2);
        (0..7).for_each(|_| _ = e.step(UP, ""));
        assert_eq!(e.letter, 4);
        let ticks = (0..).take_while(|_| e.step(0, "TALIM").is_none()).count();
        assert!((6000..6100).contains(&ticks), "{ticks}");
        (0..STAY).for_each(|_| _ = e.step(START, ""));
        assert!(e.over());
    }
}
