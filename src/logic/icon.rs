//! Colored circle icons for menu entries.
//!
//! The package ships icons for the default palette at the default size. Any other
//! color or size chosen in Settings is drawn here the first time the menu needs it.
//!
//! Explorer, not this DLL, opens the icon file, and Explorer runs outside the
//! package. So generated icons go to the package's real LocalCache folder, not to
//! an AppData path that Windows would redirect for us but not for Explorer.

use std::path::{Path, PathBuf};

pub type Rgb = [u8; 3];

/// Parses `#RRGGBB` (the `#` is optional).
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Path of the icon for `color`, drawing it if it does not exist yet.
pub fn circle_icon(install_root: &Path, color: &str, size: u32) -> Option<PathBuf> {
    // "cache" without a leading dot: makeappx drops dot-folders from the package.
    find_or_draw(&install_root.join("icons").join("cache"), generated_dir().as_deref(), color, size)
}

fn find_or_draw(shipped: &Path, generated: Option<&Path>, color: &str, size: u32) -> Option<PathBuf> {
    let rgb = parse_hex(color)?;
    // Built from the parsed value: `color` is user text and must not reach a path.
    let name = format!("color_{:02X}{:02X}{:02X}_{size}.ico", rgb[0], rgb[1], rgb[2]);
    let ready = shipped.join(&name);
    if ready.is_file() { return Some(ready); }

    let dir = generated?;
    let file = dir.join(&name);
    if file.is_file() { return Some(file); }
    // Explorer must never read a half-written icon.
    super::files::write_atomic(&file, &circle_ico(rgb, size)).ok()?;
    Some(file)
}

fn generated_dir() -> Option<PathBuf> {
    super::package::local_cache().map(|d| d.join("icons"))
}

/// An ICO file with one 32-bit image: an anti-aliased circle with a thin dark
/// edge, matching the shipped icons from `scripts/gen-icons.ps1`.
fn circle_ico(rgb: Rgb, size: u32) -> Vec<u8> {
    const HEADERS: usize = 6 + 16;
    let mask_len = (size.div_ceil(32) * 4 * size) as usize;
    let image_len = 40 + (size * size * 4) as usize + mask_len;
    let mut out = Vec::with_capacity(HEADERS + image_len);

    // ICONDIR, then ICONDIRENTRY. A width or height of 256 is stored as 0.
    for v in [0u16, 1, 1] { out.extend(v.to_le_bytes()); }
    out.extend([size as u8, size as u8, 0, 0]);
    for v in [1u16, 32] { out.extend(v.to_le_bytes()); }
    for v in [image_len as u32, HEADERS as u32] { out.extend(v.to_le_bytes()); }

    // BITMAPINFOHEADER. The height counts the image and the mask.
    for v in [40u32, size, size * 2] { out.extend(v.to_le_bytes()); }
    for v in [1u16, 32] { out.extend(v.to_le_bytes()); }
    out.extend([0u8; 24]);

    let center = size as f32 / 2.0;
    let radius = center - 1.0;
    for y in 0..size {
        for x in 0..size {
            let d = (x as f32 + 0.5 - center).hypot(y as f32 + 0.5 - center);
            let alpha = (radius + 0.5 - d).clamp(0.0, 1.0);
            let edge = (1.0 - (d - radius).abs()).clamp(0.0, 1.0);
            let shade = 1.0 - edge * 120.0 / 255.0;
            // The circle is symmetric, so bottom-up row order needs no care.
            for c in [rgb[2], rgb[1], rgb[0]] { out.push((c as f32 * shade).round() as u8); }
            out.push((alpha * 255.0).round() as u8);
        }
    }
    // The alpha channel is authoritative; the 1-bit mask stays zero.
    out.resize(HEADERS + image_len, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::test_dir::TestDir;
    use std::fs;

    #[test]
    fn hex_parsing_rejects_anything_else() {
        assert_eq!(parse_hex(" #E74c3C "), Some([0xE7, 0x4C, 0x3C]));
        // "aéabc" is 6 bytes: slicing it by bytes used to crash Settings.
        for bad in ["", "#FFF", "#GGGGGG", "+12345", "aéabc", r"..\..\"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn missing_icon_is_drawn_once_and_shipped_one_is_preferred() {
        let t = TestDir::new("icons");
        let shipped = t.mkdir("shipped");
        let made = t.path().join("made");

        let icon = find_or_draw(&shipped, Some(&made), "#123456", 48).unwrap();
        assert_eq!(icon, made.join("color_123456_48.ico"));
        assert_eq!(fs::read_dir(&made).unwrap().count(), 1, "no temp file left");

        fs::write(&icon, "kept").unwrap();
        find_or_draw(&shipped, Some(&made), "#123456", 48).unwrap();
        assert_eq!(fs::read(&icon).unwrap(), b"kept");

        let ready = shipped.join("color_ABCDEF_32.ico");
        fs::write(&ready, "x").unwrap();
        assert_eq!(find_or_draw(&shipped, Some(&made), "#abcdef", 32), Some(ready));
        assert_eq!(find_or_draw(&shipped, Some(&made), r"..\..\evil", 32), None);
    }

    #[test]
    fn ico_layout_is_consistent() {
        for size in [8u32, 32, 48, 256] {
            let ico = circle_ico([0x12, 0x34, 0x56], size);
            let declared = u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize;
            assert_eq!(ico.len(), 22 + declared);
            let px = |x: u32, y: u32| { let i = 62 + ((y * size + x) * 4) as usize; &ico[i..i + 4] };
            assert_eq!(px(size / 2, size / 2), [0x56, 0x34, 0x12, 255]);
            assert_eq!(px(0, 0)[3], 0);
        }
    }
}
