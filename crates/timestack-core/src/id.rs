//! Time-ordered record IDs.
//!
//! Feature doc: docs/features/01-foundation.md

use std::fmt;

use serde::{Deserialize, Serialize};

/// The operating system had no random bytes for a new ID.
pub use getrandom::Error as RandomError;

/// Crockford's base32 alphabet: no I, L, O or U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A unique ID that sorts by creation time: 48 bits of Unix milliseconds,
/// then 80 random bits, written as 26 Crockford base32 characters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Id(String);

impl Id {
    /// Builds an ID from a Unix time in milliseconds and 10 random bytes.
    #[must_use]
    pub fn from_parts(unix_ms: u64, random: [u8; 10]) -> Self {
        let mut value = u128::from(unix_ms & 0xFFFF_FFFF_FFFF) << 80;
        for (i, byte) in random.iter().enumerate() {
            value |= u128::from(*byte) << (8 * (9 - i));
        }
        let text = (0..26u32)
            .map(|i| {
                let digit = (value >> (5 * (25 - i))) & 0x1F;
                let index = usize::try_from(digit).unwrap_or(0);
                char::from(ALPHABET[index])
            })
            .collect();
        Self(text)
    }

    /// A new ID for the current time.
    ///
    /// # Errors
    /// When the operating system has no random source.
    pub fn generate() -> Result<Self, RandomError> {
        let mut random = [0u8; 10];
        getrandom::fill(&mut random)?;
        let ms = u64::try_from(crate::now_ms()).unwrap_or(0);
        Ok(Self::from_parts(ms, random))
    }

    /// Wraps an ID that already exists, such as one read from the database
    /// or given by a calendar provider.
    #[must_use]
    pub fn from_string(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_sort_by_time() {
        let a = Id::from_parts(1_700_000_000_000, [255; 10]);
        let b = Id::from_parts(1_700_000_000_001, [0; 10]);
        assert!(a < b, "a later millisecond sorts after any earlier ID");
        assert_eq!(a.as_str().len(), 26, "IDs are 26 characters");
    }

    #[test]
    fn generated_ids_differ() {
        let a = Id::generate().unwrap();
        let b = Id::generate().unwrap();
        assert_ne!(a, b, "two IDs made in a row differ");
    }

    #[test]
    fn zero_is_all_zero_digits() {
        assert_eq!(Id::from_parts(0, [0; 10]).as_str(), "00000000000000000000000000", "zero encodes as zeros");
    }
}
