//! Generate attributed card thumbnails from previously downloaded originals.
#[path = "../src/cursor_thumbnail.rs"]
mod cursor_thumbnail;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cache = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Pass the original preview cache directory")?,
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let themes: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(root.join("src/cursor-themes.json"))?)?;
    let destination = root.join("assets/cursor-previews");
    fs::create_dir_all(&destination)?;
    let mut manifest = serde_json::Map::new();
    let mut original_bytes = 0;
    let mut thumbnail_bytes = 0;
    for theme in themes {
        let url = theme["preview"].as_str().ok_or("Missing URL")?;
        let release = theme["release"].as_str().ok_or("Missing release")?;
        let key = format!(
            "{:x}",
            Sha256::digest(format!("{url}\n{release}").as_bytes())
        );
        let Some(original) = ["png", "jpg", "gif", "webp", "svg"]
            .iter()
            .map(|ext| cache.join(format!("{key}.{ext}")))
            .find(|file| file.is_file())
        else {
            continue;
        };
        let name = format!("{key}.webp");
        let path = destination.join(&name);
        if !path.exists() {
            fs::write(&path, cursor_thumbnail::encode(&original)?)?;
            original_bytes += fs::metadata(&original)?.len();
            thumbnail_bytes += fs::metadata(&path)?.len();
        }
        let entry = serde_json::json!({"src":format!("./assets/cursor-previews/{name}"),"preview":url,"release":release,"author":theme["author"],"repository":theme["repository"],"license":theme["license"],"licenseUrl":theme["licenseUrl"],"bytes":fs::metadata(&path)?.len()});
        manifest.insert(theme["id"].as_str().ok_or("Missing ID")?.into(), entry);
    }
    fs::write(
        root.join("src/cursor-preview-thumbnails.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    println!(
        "{} themes: unique originals {} bytes -> thumbnails {} bytes",
        manifest.len(),
        original_bytes,
        thumbnail_bytes
    );
    Ok(())
}
