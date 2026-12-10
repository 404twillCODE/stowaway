//! Generates assets/stowaway.ico and assets/logo.png. Run: cargo run -p stowaway-app --example make_icon
use image::{
    codecs::ico::{IcoEncoder, IcoFrame},
    ExtendedColorType, ImageEncoder, RgbaImage,
};

fn rrect(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    // signed distance to a rounded rectangle (negative inside)
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
    let (dx, dy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
    (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r
}

fn seg(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * abx + (py - a.1) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
    ((px - a.0 - abx * t).powi(2) + (py - a.1 - aby * t).powi(2)).sqrt()
}

fn render(n: u32) -> RgbaImage {
    let ss = 4u32;
    let mut img = RgbaImage::new(n, n);
    let s = n as f32;
    let bg = [0x14u8, 0x11, 0x0B];
    let accent = [0xF2u8, 0xA9, 0x3B];
    let lw = s * 0.055;
    for y in 0..n {
        for x in 0..n {
            let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0, 0.0, 0.0);
            for sy in 0..ss {
                for sx in 0..ss {
                    let px = (x as f32 + (sx as f32 + 0.5) / ss as f32) / s;
                    let py = (y as f32 + (sy as f32 + 0.5) / ss as f32) / s;
                    let mut col = [0.0f32; 4];
                    if rrect(px, py, 0.02, 0.02, 0.98, 0.98, 0.22) < 0.0 {
                        col = [bg[0] as f32, bg[1] as f32, bg[2] as f32, 255.0];
                        let w = lw / s;
                        let body = rrect(px, py, 0.2, 0.42, 0.8, 0.8, 0.06).abs() < w / 2.0;
                        let slat = seg(px, py, (0.2, 0.56), (0.8, 0.56)) < w * 0.35;
                        let lid = seg(px, py, (0.24, 0.36), (0.8, 0.2)) < w * 0.5;
                        let dot = ((px - 0.5).powi(2) + (py - 0.68).powi(2)).sqrt() < 0.04;
                        if body || slat || lid || dot {
                            col = [accent[0] as f32, accent[1] as f32, accent[2] as f32, 255.0];
                        }
                    }
                    r += col[0] * col[3];
                    g += col[1] * col[3];
                    b += col[2] * col[3];
                    a += col[3];
                }
            }
            let cnt = (ss * ss) as f32;
            let px = if a > 0.0 {
                [(r / a) as u8, (g / a) as u8, (b / a) as u8, (a / cnt) as u8]
            } else {
                [0, 0, 0, 0]
            };
            img.put_pixel(x, y, image::Rgba(px));
        }
    }
    img
}

fn main() {
    std::fs::create_dir_all("assets").unwrap();
    let frames: Vec<IcoFrame> = [16u32, 24, 32, 48, 64, 128, 256]
        .iter()
        .map(|&n| {
            let im = render(n);
            IcoFrame::as_png(im.as_raw(), n, n, ExtendedColorType::Rgba8).unwrap()
        })
        .collect();
    let f = std::fs::File::create("assets/stowaway.ico").unwrap();
    IcoEncoder::new(f).encode_images(&frames).unwrap();
    let big = render(512);
    let f = std::fs::File::create("assets/logo.png").unwrap();
    image::codecs::png::PngEncoder::new(f)
        .write_image(big.as_raw(), 512, 512, ExtendedColorType::Rgba8)
        .unwrap();
    println!("wrote assets/stowaway.ico and assets/logo.png");
}
