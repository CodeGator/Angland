//! Draws Angland's icon: a window of three boxes, as the designer lays them out.
//!
//! Writes `assets/angland.png` (256 px, the window's icon) and `assets/angland.ico` (16 to 256 px,
//! for the program and the installer). Run with `cargo xtask icon`.

use std::path::Path;

use image::imageops::{FilterType, resize};
use image::{Rgba, RgbaImage};

/// The size it is drawn at, then scaled down, so that edges are smooth.
const BIG: u32 = 1024;
/// The sizes in the `.ico` file.
const SIZES: [u32; 5] = [16, 32, 48, 128, 256];

const GROUND: Rgba<u8> = Rgba([22, 34, 44, 255]);
const BOX: Rgba<u8> = Rgba([96, 140, 200, 255]);
const ACCENT: Rgba<u8> = Rgba([250, 210, 30, 255]);

/// Fills a rounded rectangle.
fn rounded(
    img: &mut RgbaImage,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    radius: u32,
    color: Rgba<u8>,
) {
    let r = i64::from(radius);
    for y in y0..y1 {
        for x in x0..x1 {
            // How far inside the corner circle's square this pixel is, if it is in a corner.
            let dx = (i64::from(x0) + r - i64::from(x))
                .max(i64::from(x) - (i64::from(x1) - 1 - r))
                .max(0);
            let dy = (i64::from(y0) + r - i64::from(y))
                .max(i64::from(y) - (i64::from(y1) - 1 - r))
                .max(0);
            if dx * dx + dy * dy <= r * r {
                img.put_pixel(x, y, color);
            }
        }
    }
}

fn draw() -> RgbaImage {
    let mut img = RgbaImage::new(BIG, BIG);
    rounded(&mut img, (48, 48, BIG - 48, BIG - 48), 190, GROUND);
    // A header bar, a wide box, and two boxes side by side: a layout.
    rounded(&mut img, (160, 170, BIG - 160, 290), 40, BOX);
    rounded(&mut img, (160, 350, BIG - 160, 560), 50, BOX);
    rounded(&mut img, (160, 620, 490, 850), 50, BOX);
    rounded(&mut img, (534, 620, BIG - 160, 850), 50, ACCENT);
    img
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)?;
    Ok(out)
}

pub(crate) fn make(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let big = draw();
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets)?;

    let pictures: Vec<(u32, Vec<u8>)> = SIZES
        .iter()
        .map(|&s| png(&resize(&big, s, s, FilterType::Lanczos3)).map(|p| (s, p)))
        .collect::<Result<_, _>>()?;
    std::fs::write(
        assets.join("angland.png"),
        &pictures
            .iter()
            .find(|(s, _)| *s == 256)
            .expect("256 is a size")
            .1,
    )?;

    // An .ico is a short directory followed by the pictures, each a whole PNG file.
    let mut ico = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&u16::try_from(pictures.len()).expect("a few").to_le_bytes());
    let mut offset = 6 + 16 * pictures.len();
    for (size, data) in &pictures {
        // 256 is written as 0.
        let side = u8::try_from(*size).unwrap_or(0);
        ico.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&u32::try_from(data.len())?.to_le_bytes());
        ico.extend_from_slice(&u32::try_from(offset)?.to_le_bytes());
        offset += data.len();
    }
    for (_, data) in &pictures {
        ico.extend_from_slice(data);
    }
    std::fs::write(assets.join("angland.ico"), ico)?;
    println!("wrote assets/angland.png and assets/angland.ico");
    Ok(())
}
