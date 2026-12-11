//! Generates assets/stowaway.ico, assets/logo.png and assets/logo.svg from the shared logo geometry. Run: cargo run -p stowaway-app --example make_icon
use image::{
    codecs::ico::{IcoEncoder, IcoFrame},
    ExtendedColorType, ImageEncoder, RgbaImage,
};

/// The application icon: the shared logo geometry on the dark rounded tile, in the default accent.
fn render(n: u32) -> RgbaImage {
    let accent = stowaway_core::logo::Rgb {
        r: 0x6E,
        g: 0xA8,
        b: 0xFF,
    };
    RgbaImage::from_raw(n, n, stowaway_core::logo::render_rgba(n, accent, true)).unwrap()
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
    let acc = stowaway_core::logo::Rgb {
        r: 0x6E,
        g: 0xA8,
        b: 0xFF,
    };
    std::fs::write("assets/logo.svg", stowaway_core::logo::svg(acc, true)).unwrap();
    std::fs::write("assets/logo-mark.svg", stowaway_core::logo::svg(acc, false)).unwrap();
    println!("wrote assets/stowaway.ico, assets/logo.png and the SVGs");
}
