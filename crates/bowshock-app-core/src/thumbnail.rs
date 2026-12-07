//! The small side-view picture stored in a saved file so file browsers can show the rocket without opening it: airframe
//! and fins in outline, nose to the left, on a transparent background.

use bowshock_model::Rocket;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// The size stored in files, pixels (width, height).
pub const SIZE: (u32, u32) = (512, 160);

/// Fraction of each dimension kept free around the drawing.
const MARGIN: f64 = 0.06;

/// One closed outline in rocket coordinates `(station, signed radius)`, with its fill.
struct Shape {
    points: Vec<(f64, f64)>,
    fill: Color,
}

/// Renders `rocket` as a PNG of `width` × `height` pixels. An empty rocket gives a fully transparent image.
pub fn render(rocket: &Rocket, width: u32, height: u32) -> Vec<u8> {
    let (width, height) = (width.max(1), height.max(1));
    let Some(mut pixmap) = Pixmap::new(width, height) else {
        return Vec::new();
    };
    let body = Color::from_rgba8(0xD5, 0xDA, 0xE1, 0xFF);
    let fin = Color::from_rgba8(0x9F, 0xB3, 0xC8, 0xFF);
    let mut shapes: Vec<Shape> = Vec::new();

    for part in rocket.parts() {
        let Some(z0) = rocket.part_station(part.id) else { continue };
        let profile = part.kind.profile();
        let mut points: Vec<(f64, f64)> = profile.iter().map(|&(z, r)| (z0 + z, -r)).collect();
        points.extend(profile.iter().rev().map(|&(z, r)| (z0 + z, r)));
        shapes.push(Shape { points, fill: body });
    }
    for radial in rocket.radials() {
        let Some(outline) = radial.kind.planform() else { continue };
        let Some(station) = rocket.part_station(radial.id) else { continue };
        let Some(parent) = rocket.parts().iter().find(|p| p.id == radial.parent) else { continue };
        let Some(parent_station) = rocket.part_station(parent.id) else { continue };
        let base = parent.kind.radius_at(station - parent_station);
        for sign in [-1.0, 1.0] {
            let points = outline.iter().map(|&(z, h)| (station + z, sign * (base + h))).collect();
            shapes.push(Shape { points, fill: fin });
        }
    }

    let half = shapes.iter().flat_map(|s| s.points.iter()).fold(0.0_f64, |m, &(_, y)| m.max(y.abs()));
    let length = rocket.length();
    if shapes.is_empty() || length <= 0.0 || half <= 0.0 {
        return pixmap.encode_png().unwrap_or_default();
    }
    let scale = (f64::from(width) * (1.0 - 2.0 * MARGIN) / length).min(f64::from(height) * (1.0 - 2.0 * MARGIN) / (2.0 * half));
    let x0 = (f64::from(width) - length * scale) / 2.0;
    let y0 = f64::from(height) / 2.0;
    let place = |(z, y): (f64, f64)| ((x0 + z * scale) as f32, (y0 + y * scale) as f32);

    let mut stroke_paint = Paint::default();
    stroke_paint.set_color(Color::from_rgba8(0x39, 0x41, 0x4D, 0xFF));
    stroke_paint.anti_alias = true;
    let stroke = Stroke { width: 1.0, ..Stroke::default() };
    for shape in &shapes {
        let mut builder = PathBuilder::new();
        for (i, &p) in shape.points.iter().enumerate() {
            let (x, y) = place(p);
            if i == 0 {
                builder.move_to(x, y);
            } else {
                builder.line_to(x, y);
            }
        }
        builder.close();
        let Some(path) = builder.finish() else { continue };
        let mut fill = Paint::default();
        fill.set_color(shape.fill);
        fill.anti_alias = true;
        pixmap.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);
        pixmap.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
    }
    pixmap.encode_png().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: &[u8]) -> (png::OutputInfo, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("valid png");
        let mut buf = vec![0; reader.output_buffer_size().expect("size")];
        let info = reader.next_frame(&mut buf).expect("frame");
        (info, buf)
    }

    #[test]
    fn example_rocket_renders() {
        let rocket = Rocket::from_bytes(include_bytes!("../../bowshock-model/tests/data/v1_0_example.bowshock")).expect("golden loads");
        let (info, buf) = decode(&render(&rocket, SIZE.0, SIZE.1));
        assert_eq!((info.width, info.height), SIZE);
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert!(buf.chunks(4).any(|p| p[3] > 0));
    }

    #[test]
    fn empty_rocket_is_transparent() {
        let (info, buf) = decode(&render(&Rocket::default(), SIZE.0, SIZE.1));
        assert_eq!((info.width, info.height), SIZE);
        assert!(buf.iter().all(|&b| b == 0));
    }
}
