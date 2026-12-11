//! The side view's camera and its screen transform.

use iced::{Point, Size, Vector};

/// Where the view looks: the point `(x, r)` at the middle of the picture and how many logical pixels one unit of length (a metre)
/// takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Axial position and signed radius at the centre.
    pub centre: (f64, f64),
    /// Logical pixels per metre.
    pub scale: f64,
}

impl Camera {
    /// The camera that shows `(x0, x1, r_max)` (the box of `Prepared::fit_box`, mirrored about the axis) in `size` with a margin.
    pub fn fit(box_: (f32, f32, f32), size: Size) -> Camera {
        let (x0, x1, r) = (f64::from(box_.0), f64::from(box_.1), f64::from(box_.2));
        let (w, h) = (f64::from(size.width.max(1.0)), f64::from(size.height.max(1.0)));
        let scale = (w / (x1 - x0).max(1e-9)).min(h / (2.0 * r).max(1e-9)) * 0.96;
        Camera { centre: (0.5 * (x0 + x1), 0.0), scale }
    }

    /// The camera `factor` times closer with the point of the picture under `at` held still, within `limits` of scale.
    pub fn zoomed(&self, factor: f64, at: Point, size: Size, limits: (f64, f64)) -> Camera {
        let before = ScreenTransform { camera: *self, size };
        let (x, r) = before.to_data(at);
        let scale = (self.scale * factor).clamp(limits.0, limits.1);
        let (w, h) = (f64::from(size.width), f64::from(size.height));
        Camera { centre: (x - (f64::from(at.x) - w / 2.0) / scale, r + (f64::from(at.y) - h / 2.0) / scale), scale }
    }

    /// The camera after the picture was dragged by `by` pixels.
    pub fn panned(&self, by: Vector) -> Camera {
        Camera { centre: (self.centre.0 - f64::from(by.x) / self.scale, self.centre.1 + f64::from(by.y) / self.scale), scale: self.scale }
    }
}

/// The screen transform of the picture: data `(x, r)` to logical pixels in a rectangle of `size`, and back. `r` is signed: the picture
/// is mirrored about the axis, so a point below the axis has a negative `r`.
#[derive(Debug, Clone, Copy)]
pub struct ScreenTransform {
    pub camera: Camera,
    pub size: Size,
}

impl ScreenTransform {
    /// Pixels of the point `(x, r)`.
    pub fn to_screen(self, x: f64, r: f64) -> Point {
        let (w, h) = (f64::from(self.size.width), f64::from(self.size.height));
        let c = &self.camera;
        Point::new((w / 2.0 + (x - c.centre.0) * c.scale) as f32, (h / 2.0 - (r - c.centre.1) * c.scale) as f32)
    }

    /// The point `(x, r)` under the pixel `p` (`r` signed).
    pub fn to_data(self, p: Point) -> (f64, f64) {
        let (w, h) = (f64::from(self.size.width), f64::from(self.size.height));
        let c = &self.camera;
        ((f64::from(p.x) - w / 2.0) / c.scale + c.centre.0, -(f64::from(p.y) - h / 2.0) / c.scale + c.centre.1)
    }
}

#[cfg(test)]
mod tests {
    use super::super::prepared::tests::small;
    use super::super::prepared::Prepared;
    use super::*;
    use std::sync::Arc;

    #[test]
    fn the_screen_transform_round_trips_a_point_above_and_below_the_axis() {
        let xf = ScreenTransform { camera: Camera { centre: (0.6, 0.02), scale: 840.0 }, size: Size::new(700.0, 240.0) };
        for (x, r) in [(0.0, 0.0), (0.35, 0.038), (1.1, -0.038), (-0.2, 0.15), (0.6, -0.02)] {
            let p = xf.to_screen(x, r);
            let (bx, br) = xf.to_data(p);
            assert!((bx - x).abs() < 1e-5 && (br - r).abs() < 1e-5, "({x}, {r}) -> {p:?} -> ({bx}, {br})");
        }
        // the mirror: the same distance above and below the axis is the same distance from the axis' pixel row
        let axis = xf.to_screen(0.3, 0.0).y;
        let (up, down) = (xf.to_screen(0.3, 0.05).y, xf.to_screen(0.3, -0.05).y);
        assert!(((axis - up) - (down - axis)).abs() < 1e-3 && up < axis && down > axis, "up {up}, axis {axis}, down {down}");
        // a pointer below the axis reads the radius of its mirror
        let below = xf.to_data(Point::new(300.0, axis + 20.0));
        let above = xf.to_data(Point::new(300.0, axis - 20.0));
        assert!((below.1 + above.1).abs() < 1e-6, "{below:?} {above:?}");
    }

    #[test]
    fn zooming_holds_the_point_under_the_pointer_and_panning_moves_the_picture_with_it() {
        let size = Size::new(700.0, 240.0);
        let cam = Camera { centre: (0.6, 0.0), scale: 500.0 };
        let at = Point::new(210.0, 70.0);
        let before = ScreenTransform { camera: cam, size }.to_data(at);
        let zoomed = cam.zoomed(2.0, at, size, (1.0, 1e6));
        assert_eq!(zoomed.scale, 1000.0);
        let after = ScreenTransform { camera: zoomed, size }.to_data(at);
        assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9);
        // the limits hold
        assert_eq!(cam.zoomed(1e9, at, size, (1.0, 2000.0)).scale, 2000.0);
        // a drag of 30 px to the right moves the picture right: the centre moves left by 30 px of data
        let panned = cam.panned(Vector::new(30.0, -10.0));
        let (xf0, xf1) = (ScreenTransform { camera: cam, size }, ScreenTransform { camera: panned, size });
        let p = xf0.to_screen(0.9, 0.04);
        let q = xf1.to_screen(0.9, 0.04);
        assert!((q.x - p.x - 30.0).abs() < 1e-3 && (q.y - p.y + 10.0).abs() < 1e-3, "{p:?} -> {q:?}");
    }

    #[test]
    fn fit_frames_the_body_with_its_wake_and_keeps_the_axis_in_the_middle() {
        let p = Prepared::new(Arc::new(small(2.0)));
        let size = Size::new(800.0, 200.0);
        let cam = Camera::fit(p.fit_box(), size);
        let xf = ScreenTransform { camera: cam, size };
        let (x0, x1, r) = p.fit_box();
        let (a, b) = (xf.to_screen(f64::from(x0), f64::from(r)), xf.to_screen(f64::from(x1), -f64::from(r)));
        assert!(a.x >= 0.0 && b.x <= size.width && a.y >= 0.0 && b.y <= size.height, "{a:?} {b:?}");
        assert!((xf.to_screen(0.0, 0.0).y - size.height / 2.0).abs() < 1e-3);
    }
}
