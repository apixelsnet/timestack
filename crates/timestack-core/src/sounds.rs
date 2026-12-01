//! The sound of each kind of notification: the one Windows plays, another of
//! its sounds, none, or a .wav file the person chose.
//!
//! Feature doc: docs/features/26-reminders.md

use serde_json::Value;

/// A kind of notification with a sound of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    /// An event or task is about to start.
    Reminder,
    /// New email.
    Mail,
    /// No one replied to an email in time.
    FollowUp,
    /// The morning digest.
    Digest,
    /// A newer TimeStack is available.
    Update,
}

impl Event {
    /// Every kind, in the order Settings lists them.
    pub const ALL: [Self; 5] = [Self::Reminder, Self::Mail, Self::FollowUp, Self::Digest, Self::Update];

    /// Its name in the settings, and of its sound file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Reminder => "reminder",
            Self::Mail => "mail",
            Self::FollowUp => "followUp",
            Self::Digest => "digest",
            Self::Update => "update",
        }
    }

    /// The kind with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }
}

/// What a notification plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// What Windows plays for any notification.
    Default,
    /// Nothing.
    Silent,
    /// Another sound of Windows, by its name in a notification.
    Windows(&'static str),
    /// The person's own file.
    Own,
}

/// The sound chosen for a kind of notification. With **Notification sounds**
/// off, none plays. An unknown choice is the sound of Windows.
#[must_use]
pub fn chosen(settings: &Value, event: Event) -> Sound {
    if settings.get("sound").and_then(Value::as_bool) == Some(false) {
        return Sound::Silent;
    }
    match settings.get("sounds").and_then(|s| s.get(event.name())).and_then(Value::as_str) {
        Some("none") => Sound::Silent,
        Some("email") => Sound::Windows("ms-winsoundevent:Notification.Mail"),
        Some("message") => Sound::Windows("ms-winsoundevent:Notification.IM"),
        Some("calendar") => Sound::Windows("ms-winsoundevent:Notification.Reminder"),
        Some("own") => Sound::Own,
        _ => Sound::Default,
    }
}

/// The largest sound file, in bytes.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// The longest sound, in seconds.
const MAX_SECONDS: u64 = 10;

/// Why a file cannot be a notification sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WavError {
    /// Larger than [`MAX_BYTES`].
    #[error("The file is larger than 4 MB. Choose a shorter sound.")]
    Large,
    /// Not a .wav file, or cut short.
    #[error("The file is not a complete .wav file. Choose another one.")]
    Format,
    /// A .wav file with compressed or unusual sound.
    #[error("This .wav file cannot be used. Save it as 8-bit or 16-bit PCM, mono or stereo, then try again.")]
    Encoding,
    /// Longer than 10 seconds.
    #[error("The sound is longer than 10 seconds. Choose a shorter one.")]
    Long,
}

fn le16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Checks that a file is a short, plain (PCM) .wav file, as Windows reads it
/// when it plays. Each size in it has to agree with the others and the file.
///
/// # Errors
/// When it is not, with the reason in words for the person.
pub fn check_wav(data: &[u8]) -> Result<(), WavError> {
    if data.len() > MAX_BYTES {
        return Err(WavError::Large);
    }
    let riff = le32(data, 4).and_then(|n| usize::try_from(n).ok()).ok_or(WavError::Format)?;
    if data.get(..4) != Some(b"RIFF") || data.get(8..12) != Some(b"WAVE") || riff.checked_add(8).is_none_or(|n| n > data.len()) {
        return Err(WavError::Format);
    }
    let mut at = 12_usize;
    // Bytes a second, once the format was read.
    let mut rate: Option<u32> = None;
    while let Some(id) = data.get(at..at.saturating_add(4)) {
        let size = le32(data, at + 4).and_then(|n| usize::try_from(n).ok()).ok_or(WavError::Format)?;
        let body = at + 8;
        let end = body.checked_add(size).filter(|end| *end <= data.len()).ok_or(WavError::Format)?;
        if id == b"fmt " {
            let word = |i: usize| if size >= 16 { le16(data, body + i) } else { None };
            let long = |i: usize| if size >= 16 { le32(data, body + i) } else { None };
            let (kind, channels, bits) =
                (word(0).ok_or(WavError::Format)?, word(2).ok_or(WavError::Format)?, word(14).ok_or(WavError::Format)?);
            let (hertz, bytes, block) =
                (long(4).ok_or(WavError::Format)?, long(8).ok_or(WavError::Format)?, word(12).ok_or(WavError::Format)?);
            if rate.is_some()
                || kind != 1
                || !(1..=2).contains(&channels)
                || !matches!(bits, 8 | 16)
                || !(8_000..=192_000).contains(&hertz)
                || block != channels * (bits / 8)
                || bytes != hertz * u32::from(block)
            {
                return Err(WavError::Encoding);
            }
            rate = Some(bytes);
        } else if id == b"data" {
            let rate = rate.ok_or(WavError::Format)?;
            if size == 0 {
                return Err(WavError::Format);
            }
            return if size as u64 > u64::from(rate) * MAX_SECONDS { Err(WavError::Long) } else { Ok(()) };
        }
        // Parts start at even places.
        at = end + (size & 1);
    }
    Err(WavError::Format)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_kind_has_its_sound() {
        let s = json!({ "sounds": { "mail": "message", "digest": "none", "reminder": "own", "followUp": "loud" } });
        assert_eq!(chosen(&s, Event::Mail), Sound::Windows("ms-winsoundevent:Notification.IM"), "another one of Windows");
        assert_eq!(chosen(&s, Event::Digest), Sound::Silent, "none");
        assert_eq!(chosen(&s, Event::Reminder), Sound::Own, "a file");
        assert_eq!(chosen(&s, Event::FollowUp), Sound::Default, "one this version does not know");
        assert_eq!(chosen(&json!({}), Event::Update), Sound::Default, "not chosen");
        assert_eq!(chosen(&json!({ "sounds": 3 }), Event::Mail), Sound::Default, "unreadable");
        let off = json!({ "sound": false, "sounds": { "mail": "own" } });
        assert!(Event::ALL.into_iter().all(|e| chosen(&off, e) == Sound::Silent), "all off");
        assert!(Event::ALL.into_iter().all(|e| Event::named(e.name()) == Some(e)), "names");
        assert_eq!(Event::named("../mail"), None, "only known names");
    }

    /// A .wav file: 16-bit mono at 8,000 Hz with `bytes` of sound.
    fn wav(bytes: u32) -> Vec<u8> {
        let mut f = b"RIFF".to_vec();
        f.extend((36 + bytes).to_le_bytes());
        f.extend(b"WAVEfmt ");
        f.extend(16_u32.to_le_bytes());
        for n in [1_u16, 1] {
            f.extend(n.to_le_bytes());
        }
        f.extend(8_000_u32.to_le_bytes());
        f.extend(16_000_u32.to_le_bytes());
        for n in [2_u16, 16] {
            f.extend(n.to_le_bytes());
        }
        f.extend(b"data");
        f.extend(bytes.to_le_bytes());
        f.resize(f.len() + bytes as usize, 0);
        f
    }

    #[test]
    fn only_short_plain_wav_files() {
        assert_eq!(check_wav(&wav(16_000)), Ok(()), "a second");
        assert_eq!(check_wav(&wav(160_000)), Ok(()), "ten seconds");
        assert_eq!(check_wav(&wav(160_002)), Err(WavError::Long), "longer");
        assert_eq!(check_wav(&vec![0; MAX_BYTES + 1]), Err(WavError::Large), "too large");
        assert_eq!(check_wav(b"ID3 not a wav"), Err(WavError::Format), "an .mp3 file");
        assert_eq!(check_wav(&wav(0)), Err(WavError::Format), "no sound in it");
        let good = wav(64);
        for cut in 0..good.len() {
            assert!(check_wav(&good[..cut]).is_err(), "cut at {cut}");
        }
        let changed = |at: usize, to: &[u8]| {
            let mut f = good.clone();
            f[at..at + to.len()].copy_from_slice(to);
            check_wav(&f)
        };
        assert_eq!(changed(20, &[85, 0]), Err(WavError::Encoding), "compressed");
        assert_eq!(changed(22, &[9, 0]), Err(WavError::Encoding), "nine channels");
        assert_eq!(changed(34, &[0, 0]), Err(WavError::Encoding), "no bits");
        assert_eq!(changed(24, &[0; 4]), Err(WavError::Encoding), "no rate");
        assert_eq!(changed(28, &[255; 4]), Err(WavError::Encoding), "a rate that does not fit the rest");
        assert_eq!(changed(32, &[0, 0]), Err(WavError::Encoding), "no block size");
        assert_eq!(changed(16, &[255; 4]), Err(WavError::Format), "a part larger than the file");
        assert_eq!(changed(40, &[255; 4]), Err(WavError::Format), "more sound than the file has");
        assert_eq!(changed(4, &[255; 4]), Err(WavError::Format), "a larger file than it is");
        // A part of an odd size before the sound, as editors write.
        let mut list = good[..36].to_vec();
        list.extend(b"LIST");
        list.extend(3_u32.to_le_bytes());
        list.extend([1, 2, 3, 0]);
        list.extend(&good[36..]);
        let size = u32::try_from(list.len() - 8).unwrap();
        list[4..8].copy_from_slice(&size.to_le_bytes());
        assert_eq!(check_wav(&list), Ok(()), "other parts are passed over");
    }
}
