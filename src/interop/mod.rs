//! COM interop layer: the class ids advertised in `AppxManifest.xml`.
//!
//! Windows 11 supports no menu inside a menu of ours, but it gathers several commands of
//! one app under the app's name, and each of those may have a menu. So every line of the
//! first level is a command of its own, with a fixed "place", and unused places hide.
//! Tried on build 26300 (2026-12-28).

use windows_core::GUID;

/// Lines of the first level. The manifest declares as many commands, in this order.
pub const PLACES: usize = 12;

const FIRST_PLACE: u128 = 0x7E52B3A9_4C3E_4E6A_9C0F_8B2D1A5F6D00;

pub fn place_id(place: usize) -> GUID {
    GUID::from_u128(FIRST_PLACE + place as u128)
}

pub fn place_of(id: &GUID) -> Option<usize> {
    (0..PLACES).find(|&n| place_id(n) == *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place missing from the manifest would silently lack a line in the menu.
    #[test]
    fn the_manifest_declares_every_place_once_per_target() {
        let manifest = include_str!("../../package/AppxManifest.xml");
        for n in 0..PLACES {
            let id = format!("{:?}", place_id(n));
            assert_eq!(manifest.matches(&format!("<com:Class Id=\"{id}\"")).count(), 1, "{id}");
            // Folders, and the background of a folder.
            assert_eq!(manifest.matches(&format!("<desktop5:Verb Id=\"Place{n:02}\" Clsid=\"{id}\"")).count(), 2, "{id}");
        }
        assert_eq!(manifest.matches("<com:Class ").count(), PLACES);
        assert_eq!(place_of(&place_id(PLACES)), None);
        assert_eq!(place_of(&place_id(3)), Some(3));
    }
}
