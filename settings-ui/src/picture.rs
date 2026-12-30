//! Pictures chosen as project icons: turning them into icon files, and showing them.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use claude_projects_menu::logic::{files, icon, wt_fragment};
use eframe::egui::{self, Ui, Vec2};
use image::imageops::{self, FilterType};
use image::{ImageReader, Limits, Rgba32FImage, RgbaImage};

const MAX_FILE: u64 = 20 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;

/// Copies a picture into the data folder as an icon file and returns the copy's name.
/// The name comes from the content: programs that remember an icon by its path would
/// go on showing the old picture otherwise. `Err` is a message for the user.
pub fn import(data_dir: &Path, picture: &Path) -> Result<String, String> {
    let size = fs::metadata(picture).map_err(|e| format!("The picture could not be opened: {e}"))?.len();
    if size > MAX_FILE { return Err("This picture is too large. Choose one below 20 MB.".into()); }
    let bytes = fs::read(picture).map_err(|e| format!("The picture could not be opened: {e}"))?;
    let ico = to_ico(&bytes).ok_or("This picture could not be read. Choose another PNG or ICO file.")?;
    let name = format!("{:016x}.ico", wt_fragment::fnv1a64(&ico, 0xcbf2_9ce4_8422_2325));
    files::write_atomic(&icon::chosen_dir(data_dir).join(&name), &ico)
        .map_err(|e| format!("The icon could not be saved: {e}"))?;
    Ok(name)
}

/// Deletes the copies that no project uses any more.
pub fn remove_unused(data_dir: &Path, used: &[&str]) {
    for entry in fs::read_dir(icon::chosen_dir(data_dir)).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // A file that cannot be deleted now is tried again after the next save.
        if name.ends_with(".ico") && !used.contains(&name.as_str()) { let _ = fs::remove_file(entry.path()); }
    }
}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgba8())
}

fn to_ico(bytes: &[u8]) -> Option<Vec<u8>> {
    let picture = premultiplied(&decode(bytes)?);
    // Largest first: a program that takes the first image shrinks it instead of enlarging it.
    let images: Vec<_> = icon::SIZES.iter().rev().map(|&s| (s, fit(&picture, s).into_raw())).collect();
    Some(icon::ico_file(&images))
}

/// Without this, the invisible color of transparent pixels bleeds into the edges when
/// the picture is made smaller.
fn premultiplied(picture: &RgbaImage) -> Rgba32FImage {
    Rgba32FImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [r, g, b, a] = picture.get_pixel(x, y).0.map(|v| f32::from(v) / 255.0);
        image::Rgba([r * a, g * a, b * a, a])
    })
}

/// The whole picture, centered in a transparent square.
fn fit(picture: &Rgba32FImage, size: u32) -> RgbaImage {
    let (w, h) = picture.dimensions();
    let side = |v: u32| ((f64::from(v) * f64::from(size) / f64::from(w.max(h))).round() as u32).clamp(1, size);
    let (new_w, new_h) = (side(w), side(h));
    let small = imageops::resize(picture, new_w, new_h, FilterType::Lanczos3);
    let mut out = RgbaImage::new(size, size);
    for (x, y, p) in small.enumerate_pixels() {
        let [r, g, b, a] = p.0;
        let a = a.clamp(0.0, 1.0);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = |v: f32| if a > 0.0 { byte(v / a) } else { 0 };
        out.put_pixel(x + (size - new_w) / 2, y + (size - new_h) / 2, image::Rgba([color(r), color(g), color(b), byte(a)]));
    }
    out
}

/// Draws an icon file. Returns `false` if it could not be read.
pub fn show(ui: &mut Ui, file: &Path, side: f32, faded: bool) -> bool {
    let pixels = ((side * ui.ctx().pixels_per_point()).round() as u32).max(1);
    let id = egui::Id::unique(("picture", file, pixels));
    // `None` is remembered too, so a damaged file is not read again for every frame.
    let texture = ui.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)).unwrap_or_else(|| {
        let texture = fs::read(file).ok().and_then(|b| decode(&b)).map(|picture| {
            let small = fit(&premultiplied(&picture), pixels);
            let image = egui::ColorImage::from_rgba_unmultiplied([pixels as usize; 2], small.as_raw());
            ui.ctx().load_texture(file.to_string_lossy(), image, egui::TextureOptions::LINEAR)
        });
        ui.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    let Some(texture) = texture else { return false };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
    let tint = egui::Color32::WHITE.gamma_multiply(if faded { 0.35 } else { 1.0 });
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture.id(), rect, whole, tint);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(picture: &RgbaImage) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        picture.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_wide_picture_is_centered_and_keeps_its_color() {
        // Red, with green hidden in the transparent half.
        let picture = RgbaImage::from_fn(200, 100, |x, _| image::Rgba(if x < 100 { [255, 0, 0, 255] } else { [0, 255, 0, 0] }));
        let ico = to_ico(&png(&picture)).unwrap();
        let back = decode(&ico).unwrap();
        assert_eq!(back.dimensions(), (64, 64));
        assert_eq!(back.get_pixel(10, 32).0, [255, 0, 0, 255]);
        assert_eq!(back.get_pixel(10, 5).0[3], 0, "above the picture");
        assert!(back.pixels().all(|p| p.0[1] == 0), "hidden green shows");
        // An icon file can be chosen too.
        assert!(to_ico(&ico).is_some());
    }

    #[test]
    fn copies_are_named_by_content_and_unused_ones_go() {
        let dir = std::env::temp_dir().join(format!("clickzy-picture-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("a.png");
        let mut import_color = |c: u8| {
            fs::write(&source, png(&RgbaImage::from_pixel(3, 3, image::Rgba([c, 0, 0, 255])))).unwrap();
            import(&dir, &source).unwrap()
        };
        let (first, second) = (import_color(1), import_color(200));
        assert_ne!(first, second);
        assert!(icon::chosen_icon(&dir, &first).is_some());
        remove_unused(&dir, &[&second]);
        assert!(icon::chosen_icon(&dir, &first).is_none() && icon::chosen_icon(&dir, &second).is_some());
        fs::write(&source, "not a picture").unwrap();
        assert!(import(&dir, &source).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
