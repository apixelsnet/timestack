//! The accent color chosen in Windows Settings › Personalization › Colors,
//! through WinRT (no `unsafe`).

use windows::UI::ViewManagement::{UIColorType, UISettings};

use crate::Accent;

/// The shades Windows 11 itself uses on light and on dark; `None` when
/// Windows does not answer.
pub fn current() -> Option<Accent> {
    let settings = UISettings::new().ok()?;
    let shade = |kind| settings.GetColorValue(kind).ok().map(|c| format!("#{:02X}{:02X}{:02X}", c.R, c.G, c.B));
    Some(Accent { light: shade(UIColorType::AccentDark1)?, dark: shade(UIColorType::AccentLight2)? })
}
