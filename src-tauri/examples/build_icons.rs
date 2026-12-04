//! Rebuild the Windows multi-size ICO and preview from the editable SVG.
use std::{fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let tree = resvg::usvg::Tree::from_data(
        &fs::read(root.join("assets/app-icon.svg"))?,
        &resvg::usvg::Options::default(),
    )?;
    let mut images = Vec::new();
    for size in [16u32, 24, 32, 48, 64, 128, 256] {
        let mut pixels = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(
                size as f32 / tree.size().width(),
                size as f32 / tree.size().height(),
            ),
            &mut pixels.as_mut(),
        );
        let png = pixels.encode_png()?;
        if size == 256 {
            fs::write(root.join("assets/app-icon.png"), &png)?;
        }
        images.push((size, png));
    }
    let mut ico = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + images.len() * 16;
    for (size, png) in &images {
        ico.extend_from_slice(&[*size as u8, *size as u8, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += png.len();
    }
    for (_, png) in images {
        ico.extend_from_slice(&png);
    }
    fs::write(root.join("src-tauri/icons/icon.ico"), ico)?;
    println!("Built icon.ico (16/24/32/48/64/128/256px) and assets/app-icon.png");
    Ok(())
}
