//! ADX tracks hold minutes of stereo audio, decoded when they start.
use anyhow::Result;
use ok_soulcalibur2_converter::audio;
use std::path::Path;

pub struct Track {
    pub rate: u32,
    /// The frame a looped track goes back to.
    pub loop_at: Option<u32>,
    pub samples: Vec<i16>,
}
pub const GAIN: f32 = 0.65;

#[derive(Default)]
pub(super) struct Background {
    current: Option<usize>,
}
impl Background {
    pub fn reset(&mut self) -> bool {
        self.current.take().is_some()
    }
    pub fn update(&mut self, root: &Path, id: usize) {
        if self.current == Some(id) {
            return;
        }
        self.current = Some(id);
        match decode(root, id) {
            Ok(t) => kumite_sdk::music(t.rate, t.loop_at, GAIN, &t.samples),
            Err(e) => {
                kumite_sdk::music(48000, None, 1., &[]);
                kumite_sdk::log(&format!("music {id} unavailable: {e:#}"));
            }
        }
    }
}

pub fn decode(root: &Path, id: usize) -> Result<Track> {
    let data = kumite_fs::read(&root.join(format!("bgm/{id}.adx")))?;
    let mut pcm = audio::adx(&data)?;
    // CRI ADX version 3 says whether it goes round, and where in sample frames, before encoder padding.
    let mut loop_at = (data.get(18) != Some(&3)).then_some(0);
    if let Some(header) = data.get(..40)
        && header[18] == 3
        && header[24..28] == [0, 0, 0, 1]
    {
        let begin = u32::from_be_bytes(header[28..32].try_into()?);
        let end = u32::from_be_bytes(header[36..40].try_into()?) as usize;
        if (begin as usize) < end && end <= pcm.samples.len() / 2 {
            loop_at = Some(begin);
            pcm.samples.truncate(end * 2);
        }
    }
    Ok(Track { rate: pcm.rate, loop_at, samples: pcm.samples })
}

/// The arena's family, as the program numbers them, of a stage record.
fn family(stage: usize) -> usize {
    match stage {
        20..=160 => (stage - 20) / 14 + 1,
        161..=181 => 12,
        182..=201 => 13,
        202..=235 => 14,
        236..=316 => 15,
        _ => 16,
    }
}
/// The track of a match. `destined`: whom Arcade's seventh match is against.
pub fn battle(stage: usize, destined: Option<u8>, master: bool) -> usize {
    match destined {
        Some(5 | 2 | 15 | 23 | 24 | 25) => return 55,
        Some(6 | 11 | 12 | 13 | 20 | 22 | 26) => return 56,
        Some(1 | 3 | 4 | 17 | 18 | 21 | 28) => return 57,
        Some(_) => return 30,
        None => {}
    }
    match family(stage) {
        // Weapon Master's missions name one of these; which is provisional.
        15 if master => 44 + (stage - 246) / 7 % 6,
        16 if master => 50 + (stage - 328) / 7 % 5,
        n @ 1..=10 => 26 + n,
        n @ 11..=14 => 29 + n,
        15 => 49,
        _ => 54,
    }
}
pub fn title(stage: usize) -> &'static str {
    [
        "UNWAVERING RESOLVE",
        "GUIDED BY WIND",
        "EVIL REBORN",
        "RAISE THY SWORD",
        "BRAVE SWORD, BRAVER SOUL",
        "CHASING DEATH",
        "DESTINY AWAITS NO ONE",
        "NO TURNING BACK",
        "ETERNAL STRUGGLE",
        "HUBRIS",
        "HELLFIRE",
        "SWORD OF THE PATRIOT",
        "CONFRONTATION",
        "ORDINARY PAIN",
        "MAZE OF THE BLADE",
        "LABYRINTH OF MOONLIGHT",
    ][family(stage) - 1]
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_play_the_programs_tracks() {
        let tracks = [20, 34, 146, 160, 181, 194, 235, 253, 342].map(|stage| super::battle(stage, None, false));
        assert_eq!(tracks, [27, 28, 36, 40, 41, 42, 43, 49, 54]);
        assert_eq!([1, 2, 7, 26].map(|foe| super::battle(62, Some(foe), false)), [57, 55, 30, 56]);
    }
    #[test]
    #[ignore = "requires OK_SC2"]
    fn decode_loop_points_before_playback() -> anyhow::Result<()> {
        let root = std::path::PathBuf::from(std::env::var_os("OK_SC2").unwrap());
        for id in [1, 2, 27, 41, 75] {
            let t = super::decode(&root, id)?;
            assert!(t.samples.len().is_multiple_of(2) && (t.loop_at.unwrap() as usize) < t.samples.len() / 2);
            assert!(t.samples.iter().any(|v| v.unsigned_abs() > 327));
        }
        Ok(())
    }
}
