use image::{DynamicImage, Rgb, RgbImage, Rgba, RgbaImage};
use std::{fs, io::Write, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("请提供新的样本输出目录")?;
    if out.exists() {
        return Err("样本目录已存在，拒绝覆盖".into());
    }
    fs::create_dir_all(out.join("nested"))?;
    for (name, w, h, fmt) in [
        ("landscape.jpg", 1200, 800, image::ImageFormat::Jpeg),
        ("small.bmp", 400, 300, image::ImageFormat::Bmp),
        ("square.png", 600, 600, image::ImageFormat::Png),
    ] {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            Rgb([(x % 256) as u8, (y % 256) as u8, 100])
        }))
        .save_with_format(out.join("nested").join(name), fmt)?;
    }
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(600, 600, Rgba([255, 0, 0, 80])))
        .save(out.join("transparent.png"))?;
    fs::write(out.join("broken.jpg"), b"corrupted test image")?;
    fs::write(out.join("notes.txt"), "非图片内容应保留")?;
    let mut zip = zip::ZipWriter::new(fs::File::create(out.join("sample.zip"))?);
    let options = zip::write::SimpleFileOptions::default();
    zip.add_directory("nested/", options)?;
    zip.start_file("nested/square.png", options)?;
    zip.write_all(&fs::read(out.join("nested/square.png"))?)?;
    zip.start_file("notes.txt", options)?;
    zip.write_all(b"keep this text")?;
    zip.finish()?;
    println!("{}", out.display());
    Ok(())
}
