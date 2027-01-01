//! Cutting and marking screenshots.

use egui::{Color32, ColorImage, Rect};
use image::{Rgba, RgbaImage};

const MARK: Rgba<u8> = Rgba([255, 92, 53, 255]);
/// Surroundings kept around an element, in points. A misalignment is only
/// visible next to its neighbours.
const MARGIN: f32 = 48.0;
/// A picture sent by itself may not be larger, as the person in front of the app could
/// do nothing about a server that refuses it. This is the width of a 4K screen.
const MAX_SIDE: u32 = 3840;
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// The whole window and the part around `rects`, both with the rects outlined.
pub(crate) fn render(shot: &ColorImage, scale: f32, rects: &[Rect]) -> (RgbaImage, RgbaImage) {
    let [width, height] = shot.resolution().map(|v| v as u32);
    let mut window = RgbaImage::from_fn(width, height, |x, y| {
        let c: Color32 = shot.pixels()[(y * width + x) as usize];
        Rgba(c.to_srgba_unmultiplied())
    });
    let thickness = (2.0 * scale).round().max(1.0) as i64;
    for rect in rects {
        outline(&mut window, *rect * scale, thickness);
    }
    let bounds = rects
        .iter()
        .copied()
        .reduce(|a, b| a.union(b))
        .map_or(Rect::EVERYTHING, |r| r.expand(MARGIN) * scale);
    let clamp = |v: f32, max: u32| v.round().clamp(0.0, max as f32) as u32;
    let (x0, x1) = (clamp(bounds.min.x, width), clamp(bounds.max.x, width));
    let (y0, y1) = (clamp(bounds.min.y, height), clamp(bounds.max.y, height));
    let element = image::imageops::crop_imm(
        &window,
        x0,
        y0,
        x1.saturating_sub(x0).max(1),
        y1.saturating_sub(y0).max(1),
    )
    .to_image();
    (window, element)
}

/// The picture as PNG, made smaller if a server could refuse it.
pub(crate) fn png_to_send(mut image: RgbaImage) -> image::ImageResult<Vec<u8>> {
    loop {
        let mut png = Vec::new();
        let (width, height) = image.dimensions();
        if width.max(height) <= MAX_SIDE {
            let out = &mut std::io::Cursor::new(&mut png);
            image.write_to(out, image::ImageFormat::Png)?;
            if png.len() <= MAX_BYTES {
                return Ok(png);
            }
        }
        let half = |side: u32| (side / 2).max(1);
        image = image::imageops::thumbnail(&image, half(width), half(height));
    }
}

/// Drawn just outside the rectangle, so the element itself stays untouched.
fn outline(image: &mut RgbaImage, rect: Rect, thickness: i64) {
    let (x0, y0) = (rect.min.x.round() as i64, rect.min.y.round() as i64);
    let (x1, y1) = (rect.max.x.round() as i64, rect.max.y.round() as i64);
    let mut fill = |xs: std::ops::Range<i64>, ys: std::ops::Range<i64>| {
        for y in ys.start.max(0)..ys.end.min(i64::from(image.height())) {
            for x in xs.start.max(0)..xs.end.min(i64::from(image.width())) {
                image.put_pixel(x as u32, y as u32, MARK);
            }
        }
    };
    let t = thickness;
    fill(x0 - t..x1 + t, y0 - t..y0);
    fill(x0 - t..x1 + t, y1..y1 + t);
    fill(x0 - t..x0, y0..y1);
    fill(x1..x1 + t, y0..y1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_follows_scale_and_leaves_the_element_untouched() {
        let shot = ColorImage::filled([400, 200], Color32::BLACK);
        let rect = Rect::from_min_max(egui::pos2(90.0, 50.0), egui::pos2(110.0, 60.0));
        let (window, element) = render(&shot, 2.0, &[rect]);
        assert_eq!(window.dimensions(), (400, 200));
        // 20×10 pt plus 48 pt on each side at 2×, cut off at the bottom edge.
        assert_eq!(element.dimensions(), (232, 196));
        assert_eq!(*window.get_pixel(180, 100), Rgba([0, 0, 0, 255]));
        assert_eq!(*window.get_pixel(179, 100), MARK);
    }

    #[test]
    fn element_outside_the_picture_does_not_panic() {
        let shot = ColorImage::filled([10, 10], Color32::BLACK);
        let rect = Rect::from_min_max(egui::pos2(500.0, 500.0), egui::pos2(510.0, 510.0));
        render(&shot, 1.0, &[rect]);
    }

    #[test]
    fn pictures_to_send_are_made_smaller() {
        let size = |image: RgbaImage| {
            let png = png_to_send(image).unwrap();
            assert!(png.len() <= MAX_BYTES);
            image::load_from_memory(&png).unwrap().into_rgba8()
        };
        let small = RgbaImage::from_pixel(300, 200, MARK);
        assert_eq!(size(small.clone()), small);
        assert_eq!(size(RgbaImage::new(6016, 3384)).dimensions(), (3008, 1692));
        // Noise cannot be compressed.
        let mut state = 1_u32;
        let noise = RgbaImage::from_fn(1500, 1000, |_, _| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Rgba(state.to_be_bytes())
        });
        assert_eq!(size(noise).dimensions(), (750, 500));
    }
}
