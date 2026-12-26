//! Original US Sofdec movies and the illustrated Arcade epilogues.
//! Timelines use the engine's 60 Hz clock, independent of redraw rate.
use super::{
    board::{Board, MIDDLE},
    hud::Art,
    tale::{self, Tale},
    Key,
};
use anyhow::{ensure, Context, Result};
use kumite_sdk::ui::{pos2, vec2, Align2, Color32, FontId, Painter, Rect, Texture};
use ok_pak_assets::console::formats::pss;
use ok_soulcalibur2_converter::{archive::sections, audio, texture};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// How long a caption lasts, and how long it takes to come and, over the next one, to go.
const PAGE: usize = 480;
const FADE: usize = 128;
/// When the last picture goes, and the end.
const LAST: usize = 4 * PAGE + 240;
const END: usize = LAST + FADE + 60;
/// How far what is there `from` one tick `to` another is seen.
fn seen(tick: usize, from: usize, to: usize) -> f32 {
    let part = |t: usize| (tick.saturating_sub(t) as f32 / FADE as f32).min(1.);
    part(from) - part(to)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Item {
    Movie(usize),
    Story(usize),
    /// Weapon Master's opening and ending.
    Tale(usize),
}
impl Item {
    /// The movies, and the two tales after them.
    pub fn numbered(n: usize) -> Self {
        if n > 2 {
            Self::Tale(n - 3)
        } else {
            Self::Movie(n)
        }
    }
}

// The story bank orders Charade, Necrid, Yun and the platform guests
// differently from the fighting roster. The US PS2 disc has Heihachi's art.
fn story_index(slot: usize) -> Option<usize> {
    match slot {
        0..=15 => Some(slot),
        16 => Some(17),
        17 => Some(18),
        18 => Some(16),
        23 => Some(20),
        _ => None,
    }
}

fn u32_at(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).context("short story table")?.try_into()?) as usize)
}

fn captions(b: &[u8], index: usize) -> Result<Vec<String>> {
    let count = u32_at(b, 4)?;
    ensure!(u32_at(b, 0)? == 1 && count <= 256 && index < count / 4, "invalid story table");
    let start = 8 + 4 * count;
    let mut out = Vec::new();
    for i in index * 4..index * 4 + 4 {
        let at = start.checked_add(u32_at(b, 8 + i * 4)?).context("story offset")?;
        let bytes = b.get(at..).context("missing story line")?;
        let text = std::str::from_utf8(&bytes[..bytes.iter().position(|&v| v == 0).context("unterminated story line")?])?.trim();
        out.push(text.to_owned());
    }
    Ok(out)
}

type Picture = ([u32; 2], Vec<u8>);

struct Pages {
    images: [Picture; 2],
    lines: Vec<String>,
}
impl Pages {
    fn read(b: &[u8], index: usize) -> Result<Self> {
        let parts = sections(b);
        let lines = captions(parts.get(1).context("missing ending text")?, index)?;
        let bank = texture::textures(parts[0])?;
        let picture = |i: usize| -> Result<Picture> {
            let tex = bank.get(i).context("missing ending artwork")?;
            ensure!(tex.w > 0 && tex.h > 0 && tex.w <= 1024 && tex.h <= 1024, "invalid ending size");
            Ok(([tex.w, tex.h], tex.decode()))
        };
        Ok(Self { images: [picture(0)?, picture(1)?], lines })
    }
}

fn soundtrack(bytes: Arc<[u8]>) -> Result<audio::Pcm> {
    let mut stream = pss::Demux::new(bytes.clone());
    let mut adx = Vec::new();
    while let Some(packet) = stream.next_packet().map_err(anyhow::Error::msg)? {
        if packet.stream == 0xc0 {
            ensure!(adx.len() + packet.payload.len() <= 16 * 1024 * 1024, "excessive movie audio");
            adx.extend_from_slice(&bytes[packet.payload]);
        }
    }
    audio::adx(&adx)
}

enum Media {
    Loading,
    Film(Box<pss::Movie>),
    Book(Pages),
    Tale(Box<Tale>),
}
pub(super) struct Player {
    pub item: Item,
    paths: Vec<PathBuf>,
    next: Option<usize>,
    media: Media,
    tick: usize,
    decoded: usize,
    pixels: Option<Picture>,
    texture: Option<Texture>,
    sound: Option<audio::Pcm>,
    /// Its last picture stays.
    pub waits: bool,
}
impl Player {
    pub fn new(root: &Path, item: Item) -> Result<Box<Self>> {
        let paths = match item {
            Item::Movie(n) => vec![root.join(format!("movie/{n}.sfd"))],
            Item::Story(slot) => vec![root.join(format!("olk/2-{}.bin", 65 + story_index(slot).context("no individual ending for this fighter")?))],
            Item::Tale(n) => {
                ensure!(n < 2, "--movie expects 0 to 4");
                Tale::files(root, n)
            }
        };
        kumite_fs::prefetch(&paths);
        Ok(Box::new(Self { item, paths, next: None, media: Media::Loading, tick: 0, decoded: 0, pixels: None, texture: None, sound: None, waits: false }))
    }
    pub fn finale(root: &Path, fighter: usize) -> Result<Box<Self>> {
        let mut out = Self::new(root, Item::Movie(2))?;
        out.next = story_index(fighter).map(|_| fighter);
        Ok(out)
    }
    pub fn next(&self, root: &Path) -> Option<Box<Self>> {
        self.next.and_then(|i| Self::new(root, Item::Story(i)).ok())
    }
    pub fn load(&mut self, root: &Path, with_audio: bool) -> Result<bool> {
        if !matches!(self.media, Media::Loading) || !kumite_fs::ready(&self.paths) {
            return Ok(false);
        }
        if let Item::Tale(n) = self.item {
            self.media = Media::Tale(Box::new(Tale::new(root, n)?));
            return Ok(true);
        }
        let bytes = kumite_fs::read(&self.paths[0])?;
        self.media = match self.item {
            Item::Tale(_) => unreachable!("read above"),
            Item::Story(slot) => Media::Book(Pages::read(&bytes, story_index(slot).context("missing ending")?)?),
            Item::Movie(_) => {
                let bytes: Arc<[u8]> = bytes.into();
                let decoder = pss::Movie::open(bytes.clone()).map_err(anyhow::Error::msg)?;
                let (w, h) = decoder.size();
                ensure!(w > 0 && w <= 1024 && h > 0 && h <= 1024, "invalid movie size");
                if with_audio {
                    self.sound = soundtrack(bytes).map_err(|e| kumite_sdk::log(&format!("movie audio: {e}"))).ok();
                }
                Media::Film(Box::new(decoder))
            }
        };
        self.seek(0)?;
        Ok(true)
    }
    pub fn play_sound(&mut self) {
        if let Some(pcm) = self.sound.take() {
            kumite_sdk::music(pcm.rate, None, 1., &pcm.samples);
        }
    }
    /// The track that plays under it.
    pub fn track(&self) -> usize {
        match (self.item, &self.media) {
            (Item::Tale(1), Media::Tale(tale)) if tale.tick() >= tale::NAMES => tale::MUSIC[2],
            (Item::Tale(n), _) => tale::MUSIC[n],
            _ => 75,
        }
    }
    pub fn step(&mut self) -> Result<bool> {
        self.seek(self.tick + 1)
    }
    pub fn seek(&mut self, tick: usize) -> Result<bool> {
        let tick = if self.waits { tick.min(LAST) } else { tick };
        match &mut self.media {
            Media::Loading => return Ok(false),
            Media::Tale(tale) => return Ok(tale.step()),
            Media::Book(pages) => {
                if tick >= END {
                    return Ok(true);
                }
                let image = usize::from(tick >= 2 * PAGE);
                if self.decoded != image + 1 {
                    self.pixels = Some(pages.images[image].clone());
                    self.decoded = image + 1;
                }
            }
            Media::Film(video) => {
                let wanted = (tick as f64 * video.fps() / 60.).floor() as usize + 1;
                while self.decoded < wanted {
                    let Some(frame) = video.next_picture() else {
                        if let Some(e) = video.error() {
                            anyhow::bail!("movie decode: {e}")
                        }
                        return Ok(true);
                    };
                    self.decoded += 1;
                    if self.decoded == wanted {
                        self.pixels = Some(([frame.width as u32, frame.height as u32], frame.to_rgba()));
                    }
                }
            }
        }
        self.tick = tick;
        Ok(false)
    }
    pub fn input(&mut self, key: Key) -> bool {
        match key {
            Key::Back | Key::Start => true,
            Key::Left if matches!(self.media, Media::Book(_)) => self.seek((self.tick / PAGE).saturating_sub(1) * PAGE).unwrap_or(true),
            Key::Right | Key::Button(0..=2) if matches!(self.media, Media::Book(_)) => self.seek((self.tick / PAGE + 1) * PAGE).unwrap_or(true),
            Key::Button(0..=2) => true,
            _ => false,
        }
    }
    pub fn paint(&mut self, p: &Painter, art: &mut Art, root: &Path) -> Result<()> {
        let screen = p.screen;
        p.rect_filled(screen, 0., Color32::BLACK);
        if let Media::Tale(tale) = &self.media {
            return tale.paint(&mut Board::new(p, art, root));
        }
        if let Some((size, rgba)) = self.pixels.take() {
            if let Some(t) = &self.texture {
                t.set(size, &rgba)
            } else {
                self.texture = Some(Texture::new(size, true, &rgba))
            }
        }
        let Some(tex) = &self.texture else {
            p.text(screen.center(), Align2::CENTER_CENTER, "LOADING", FontId::proportional(20.), Color32::WHITE);
            return Ok(());
        };
        let aspect = if self.item == Item::Movie(0) { 16. / 9. } else { 4. / 3. };
        let h = screen.height().min(screen.width() / aspect);
        let rect = Rect::from_center_size(screen.center(), vec2(h * aspect, h));
        let Media::Book(book) = &self.media else {
            p.image(tex.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
            return Ok(());
        };
        let from = if self.decoded == 1 { 0 } else { 2 * PAGE };
        let to = if self.decoded == 1 { PAGE } else { LAST };
        p.image(tex.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE.gamma_multiply(seen(self.tick, from, to)));
        let b = Board::new(p, art, root);
        for (i, line) in book.lines.iter().enumerate() {
            let alpha = seen(self.tick, i * PAGE, (i + 1) * PAGE);
            if alpha > 0. {
                for (row, text) in line.lines().enumerate() {
                    b.text(MIDDLE, 0, [320., 349.5 + 20. * row as f32], 0.8, Color32::WHITE.gamma_multiply(alpha), text);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stories_follow_the_disc_order_and_reject_invalid_offsets() {
        assert_eq!((0..24).filter_map(story_index).count(), 20);
        assert_eq!(story_index(23), Some(20));
        assert_eq!(story_index(18), Some(16));
        assert_eq!(story_index(19), None);
        let mut data = vec![0; 26];
        data[0] = 1;
        data[4] = 4;
        data[24] = b'A';
        assert_eq!(captions(&data, 0).unwrap(), ["A"; 4]);
        assert!(captions(&data[..25], 0).is_err());
        data[8..12].fill(255);
        assert!(captions(&data, 0).is_err());
        assert!(captions(&data, 1).is_err());
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn us_ending_art_and_captions_are_present() -> Result<()> {
        let root = PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        for i in 0..24 {
            let Some(mut player) = Player::finale(&root, i)?.next(&root) else {
                assert!((19..=22).contains(&i));
                continue;
            };
            assert!(player.load(&root, false)?);
            assert!(!player.seek(PAGE * 2)?, "missing second picture for {i}");
            assert_eq!(player.decoded, 2);
            assert!(!player.input(Key::Left));
            assert_eq!(player.decoded, 1);
            player.waits = true;
            assert!(!player.seek(LAST + 1)? && player.tick == LAST);
            player.waits = false;
            assert!(player.seek(END)?);
        }
        Ok(())
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn us_movies_decode_with_stereo_sound_and_finish() -> Result<()> {
        let root = PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        for (id, count) in [4464, 719, 479].into_iter().enumerate() {
            let mut movie = Player::new(&root, Item::Movie(id))?;
            assert!(movie.load(&root, true)?);
            let sound = movie.sound.take().context("missing movie audio")?;
            assert_eq!((sound.channels, sound.rate), (2, 48000));
            assert!(!movie.seek(60)?);
            assert_eq!(movie.decoded, 30);
            assert!(movie.seek(10000)?);
            assert_eq!(movie.decoded, count);
        }
        Ok(())
    }
}
