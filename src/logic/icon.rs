//! Icons for menu entries: colored circles, and the pictures chosen for projects.
//!
//! The package ships icons for the default palette. Any other color chosen in Settings
//! is drawn here the first time the menu needs it.
//!
//! A menu icon is 16 pixels wide at 100% screen scaling and grows with the scaling.
//! Windows shrinks a larger image badly, so every file holds one image per size.
//!
//! Explorer, not this DLL, opens the icon file, and Explorer runs outside the
//! package. So generated icons go to the package's real LocalCache folder, not to
//! an AppData path that Windows would redirect for us but not for Explorer.

use std::path::{Path, PathBuf};

pub type Rgb = [u8; 3];

/// Menu icon sizes at 100, 125, 150, 175, 200, 250, 300 and 400% scaling.
/// `scripts/gen-icons.ps1` uses the same list.
pub const SIZES: [u32; 8] = [16, 20, 24, 28, 32, 40, 48, 64];

/// Parses `#RRGGBB` (the `#` is optional).
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Path of the icon for `color`, drawing it if it does not exist yet.
pub fn circle_icon(install_root: &Path, color: &str) -> Option<PathBuf> {
    // "cache" without a leading dot: makeappx drops dot-folders from the package.
    find_or_draw(&install_root.join("icons").join("cache"), generated_dir().as_deref(), color)
}

fn find_or_draw(shipped: &Path, generated: Option<&Path>, color: &str) -> Option<PathBuf> {
    let rgb = parse_hex(color)?;
    // Built from the parsed value: `color` is user text and must not reach a path.
    let name = format!("color_{:02X}{:02X}{:02X}.ico", rgb[0], rgb[1], rgb[2]);
    let ready = shipped.join(&name);
    if ready.is_file() { return Some(ready); }

    let dir = generated?;
    let file = dir.join(&name);
    if file.is_file() { return Some(file); }
    // Explorer must never read a half-written icon.
    super::files::write_atomic(&file, &circle_ico(rgb)).ok()?;
    Some(file)
}

fn generated_dir() -> Option<PathBuf> {
    super::package::local_cache().map(|d| d.join("icons"))
}

/// Where Settings keeps its copies of the pictures chosen for projects. The menu and
/// Windows Terminal use the copy, so the original may be moved, deleted or offline.
pub fn chosen_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("icons")
}

/// The copy called `name`, or `None` if it is gone. `name` comes from the settings file
/// and must not lead to another folder.
pub fn chosen_icon(data_dir: &Path, name: &str) -> Option<PathBuf> {
    let plain = name.strip_suffix(".ico")?;
    if plain.is_empty() || !plain.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    Some(chosen_dir(data_dir).join(name)).filter(|f| f.is_file())
}

/// An ICO file with a circle in every size, matching the shipped icons.
fn circle_ico(rgb: Rgb) -> Vec<u8> {
    ico_file(&SIZES.map(|size| (size, circle_pixels(rgb, size))))
}

/// An ICO file with the given images: the size of each, and its RGBA pixels from the top.
pub fn ico_file(pictures: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = pictures.iter().map(|(size, rgba)| ico_image(*size, rgba)).collect();
    let mut offset = 6 + 16 * images.len();

    // ICONDIR, then one ICONDIRENTRY per image.
    let mut out = Vec::with_capacity(offset + images.iter().map(Vec::len).sum::<usize>());
    for v in [0u16, 1, images.len() as u16] { out.extend(v.to_le_bytes()); }
    for ((size, _), image) in pictures.iter().zip(&images) {
        out.extend([*size as u8, *size as u8, 0, 0]);
        for v in [1u16, 32] { out.extend(v.to_le_bytes()); }
        for v in [image.len() as u32, offset as u32] { out.extend(v.to_le_bytes()); }
        offset += image.len();
    }
    for image in images { out.extend(image); }
    out
}

/// One 32-bit image of an ICO file.
fn ico_image(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mask_len = (size.div_ceil(32) * 4 * size) as usize;
    let len = 40 + (size * size * 4) as usize + mask_len;
    let mut out = Vec::with_capacity(len);

    // BITMAPINFOHEADER. The height counts the image and the mask.
    for v in [40u32, size, size * 2] { out.extend(v.to_le_bytes()); }
    for v in [1u16, 32] { out.extend(v.to_le_bytes()); }
    out.extend([0u8; 24]);

    // Rows are stored from the bottom up.
    for row in rgba.chunks_exact(size as usize * 4).rev() {
        for p in row.chunks_exact(4) { out.extend([p[2], p[1], p[0], p[3]]); }
    }
    // The alpha channel is authoritative; the 1-bit mask stays zero.
    out.resize(len, 0);
    out
}

/// An anti-aliased circle, 13/16 of the size like Windows' own icons.
fn circle_pixels(rgb: Rgb, size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let center = size as f32 / 2.0;
    let radius = size as f32 * 6.5 / 16.0;
    for y in 0..size {
        for x in 0..size {
            let d = (x as f32 + 0.5 - center).hypot(y as f32 + 0.5 - center);
            let alpha = (radius + 0.5 - d).clamp(0.0, 1.0);
            out.extend([rgb[0], rgb[1], rgb[2], (alpha * 255.0).round() as u8]);
        }
    }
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

        let icon = find_or_draw(&shipped, Some(&made), "#123456").unwrap();
        assert_eq!(icon, made.join("color_123456.ico"));
        assert_eq!(fs::read_dir(&made).unwrap().count(), 1, "no temp file left");

        fs::write(&icon, "kept").unwrap();
        find_or_draw(&shipped, Some(&made), "#123456").unwrap();
        assert_eq!(fs::read(&icon).unwrap(), b"kept");

        let ready = shipped.join("color_ABCDEF.ico");
        fs::write(&ready, "x").unwrap();
        assert_eq!(find_or_draw(&shipped, Some(&made), "#abcdef"), Some(ready));
        assert_eq!(find_or_draw(&shipped, Some(&made), r"..\..\evil"), None);
    }

    #[test]
    fn only_a_copy_in_our_own_folder_is_used() {
        let t = TestDir::new("chosen_icons");
        fs::create_dir(chosen_dir(t.path())).unwrap();
        let file = chosen_dir(t.path()).join("0a1b.ico");
        fs::write(&file, "x").unwrap();
        fs::write(t.path().join("ff.ico"), "x").unwrap();
        assert_eq!(chosen_icon(t.path(), "0a1b.ico"), Some(file));
        for bad in ["", ".ico", "0a1c.ico", "0a1b", r"..\ff.ico", "../ff.ico", r"C:\a.ico", r"\\server\a.ico"] {
            assert_eq!(chosen_icon(t.path(), bad), None, "{bad}");
        }
    }

    #[test]
    fn rows_are_stored_from_the_bottom_up() {
        let ico = ico_file(&[(2, vec![1, 2, 3, 4, 0, 0, 0, 0, 0, 0, 0, 0, 5, 6, 7, 8])]);
        let image = images(&ico)[0].1;
        assert_eq!(image[40..56], [0, 0, 0, 0, 7, 6, 5, 8, 3, 2, 1, 4, 0, 0, 0, 0]);
    }

    /// Each image of an ICO file: its size and its bytes.
    fn images(ico: &[u8]) -> Vec<(u32, &[u8])> {
        let number = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
        (0..u16::from_le_bytes([ico[4], ico[5]]) as usize).map(|i| {
            let entry = 6 + 16 * i;
            let (len, offset) = (number(entry + 8), number(entry + 12));
            // A width of 256 is stored as 0.
            (if ico[entry] == 0 { 256 } else { ico[entry] as u32 }, &ico[offset..offset + len])
        }).collect()
    }

    #[test]
    fn drawn_icon_has_a_sharp_image_for_every_scaling() {
        let ico = circle_ico([0x12, 0x34, 0x56]);
        let images = images(&ico);
        assert_eq!(images.iter().map(|i| i.0).collect::<Vec<_>>(), SIZES);
        assert_eq!(ico.len(), 6 + 16 * SIZES.len() + images.iter().map(|i| i.1.len()).sum::<usize>());
        for (size, image) in images {
            assert_eq!(image[4..8], size.to_le_bytes());
            let px = |x: u32, y: u32| { let i = 40 + ((y * size + x) * 4) as usize; &image[i..i + 4] };
            assert_eq!(px(size / 2, size / 2), [0x56, 0x34, 0x12, 255]);
            assert_eq!(px(0, 0)[3], 0);
        }
    }

    /// With one 32-pixel image per file, Windows blurred every icon at 100% scaling.
    #[test]
    fn shipped_icons_have_an_image_for_every_scaling() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons");
        let files = |dir: &Path| fs::read_dir(dir).unwrap().map(|e| e.unwrap().path())
            .filter(|p| p.is_file()).collect::<Vec<_>>();
        let cache = folder.join("cache");
        for color in crate::logic::config::default_palette() {
            assert!(find_or_draw(&cache, None, &color).is_some(), "{color} is not shipped");
        }
        for file in files(&folder).into_iter().chain(files(&cache)) {
            let ico = fs::read(&file).unwrap();
            let found: Vec<u32> = images(&ico).iter().map(|i| i.0).collect();
            assert!(SIZES.iter().all(|s| found.contains(s)), "{}: {found:?}", file.display());
        }
    }
}
