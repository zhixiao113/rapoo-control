use image::{DynamicImage, ImageFormat, ImageReader};
use std::{fs, io::Cursor, path::Path};
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 400;
pub fn encode(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    if metadata.len() == 0 || metadata.len() > 8 * 1024 * 1024 {
        return Err("预览图片大小无效".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let image = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    {
        let tree = resvg::usvg::Tree::from_data(&bytes, &resvg::usvg::Options::default())
            .map_err(|e| e.to_string())?;
        let scale = (WIDTH as f32 / tree.size().width())
            .min(HEIGHT as f32 / tree.size().height())
            .min(1.0);
        let width = (tree.size().width() * scale).round().max(1.0) as u32;
        let height = (tree.size().height() * scale).round().max(1.0) as u32;
        let mut pixels = resvg::tiny_skia::Pixmap::new(width, height).ok_or("无法生成缩略图")?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        // tiny-skia stores premultiplied RGBA; unpremultiply before encoding.
        let rgba = pixels
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let color = pixel.demultiply();
                [color.red(), color.green(), color.blue(), color.alpha()]
            })
            .collect();
        DynamicImage::ImageRgba8(
            image::RgbaImage::from_raw(width, height, rgba).ok_or("缩略图格式无效")?,
        )
    } else {
        let mut reader = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        reader
            .decode()
            .map_err(|e| e.to_string())?
            .thumbnail(WIDTH, HEIGHT)
    };
    let mut output = Cursor::new(Vec::new());
    // Lossless WebP keeps transparency and small pointer outlines crisp.
    image
        .write_to(&mut output, ImageFormat::WebP)
        .map_err(|e| e.to_string())?;
    Ok(output.into_inner())
}
