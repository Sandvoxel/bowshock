//! Canvas drawing for [`Markers`]: exploded leaders, stage seams, stage brackets, and CG/CP balance marks.

use std::f32::consts::TAU;

use glam::Vec3;
use iced::widget::canvas::{Frame, LineDash, Path, Stroke, Text};
use iced::{alignment, Point, Size, Vector};

use super::{margin_color, pin, Markers, ARROW, DIAMOND, GLYPH_R, STAGE_PAD, STAGE_STRIP_EDGE};
use bowshock_app_core::Selection;
use bowshock_ui::theme::MONO;
use bowshock_ui::tokens::{Tokens, TEXT_LABEL};
use bowshock_ui::ui::bare;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::marks::{cg_glyph, cp_glyph};

impl Markers<'_> {
    /// Draws all non-hit viewport overlays into `frame`.
    pub(super) fn draw_overlay(&self, frame: &mut Frame, t: &Tokens, size: Size) {
        let (stage_row, _) = self.rows(size);
        let body = self.body_px(size);
        if self.explode > 0.01 {
            self.draw_exploded_leaders(frame, t, size);
        }
        self.draw_seams(frame, t, size, body);
        if self.stages.len() > 1 && self.explode < 0.01 {
            self.draw_stage_brackets(frame, t, size, stage_row);
        }
        self.draw_balance(frame, t, size, body);
    }

    /// Exploded view: dashed leaders from each internal part back to its station.
    fn draw_exploded_leaders(&self, frame: &mut Frame, t: &Tokens, size: Size) {
        for l in &self.mesh.leaders {
            let a = self.camera.project(l.origin + Vec3::new(0.0, 0.0, l.offset.z * self.explode), size);
            let b = self.camera.project(l.origin + l.offset * self.explode + self.camera.right() * l.radius, size);
            frame.stroke(&Path::line(a, b), dotted(t.ink_faint.scale_alpha(self.explode)));
        }
    }

    /// Separation seams, labels and draggable diamonds.
    fn draw_seams(&self, frame: &mut Frame, t: &Tokens, size: Size, body: f32) {
        let back = self.camera.back();
        for seam in self.seams() {
            let selected = self.selection == Selection::Separation(seam.stage);
            let color = if seam.issue { t.warn } else { t.accent };
            let r = self.radius_at(seam.station);
            let ring: Vec<(Point, bool)> = (0..=48)
                .map(|i| {
                    let a = TAU * i as f32 / 48.0;
                    let (s, c) = a.sin_cos();
                    (self.camera.project(Vec3::new(r * c, r * s, seam.station), size), Vec3::new(c, s, 0.0).dot(back) > -0.02)
                })
                .collect();
            let arc = Path::new(|b| {
                let mut pen = false;
                for &(p, visible) in &ring {
                    match (visible, pen) {
                        (true, false) => {
                            b.move_to(p);
                            pen = true;
                        }
                        (true, true) => b.line_to(p),
                        (false, _) => pen = false,
                    }
                }
            });
            frame.stroke(&arc, if seam.issue { dashed(color) } else { Stroke::default().with_color(color).with_width(1.0) });

            let c = self.axis(seam.station, size);
            let tag_color = if selected || seam.issue { color } else { t.ink_muted };
            let station = bare(f64::from(seam.station), Quantity::Length, self.units);
            let words = if seam.issue { format!("NO JOINT · {station}") } else { format!("SEPARATION · {station}") };
            // To the left of the body on a plate of the ground, clear of the stage brackets and balance marks.
            let w = words.chars().count() as f32 * TEXT_LABEL * 0.62 + 8.0;
            let at = Point::new(c.x - body - 14.0, c.y);
            frame.fill_rectangle(Point::new(at.x - w, at.y - TEXT_LABEL / 2.0 - 3.0), Size::new(w + 4.0, TEXT_LABEL + 6.0), t.bg_000.scale_alpha(0.82));
            label(frame, words, at, tag_color, alignment::Horizontal::Right, alignment::Vertical::Center);

            if !seam.issue {
                if self.dragging == Some(seam.stage) {
                    for joint in self.rocket.separation_joints(seam.stage) {
                        let at = self.axis(joint.station as f32, size);
                        frame.fill(&diamond(at, DIAMOND * 0.8), t.bg_000);
                        frame.stroke(&diamond(at, DIAMOND * 0.8), Stroke::default().with_color(t.accent).with_width(1.0));
                    }
                }
                let d = diamond(c, DIAMOND);
                frame.fill(&d, if selected { t.accent } else { t.bg_000 });
                frame.stroke(&d, Stroke::default().with_color(t.accent).with_width(1.5));
            }
        }
    }

    /// Stage brackets beside the rocket, or pinned to the right edge when the view turns axial.
    fn draw_stage_brackets(&self, frame: &mut Frame, t: &Tokens, size: Size, stage_row: f32) {
        let named: Vec<(f32, f32, String)> = self
            .stages
            .iter()
            .map(|s| {
                let motors: Vec<&str> = self.motors.iter().filter(|(i, _)| *i == s.index).map(|(_, m)| m.as_str()).collect();
                let mut name = format!("STAGE {}", s.index);
                if s.index == self.stages.len() {
                    name.push_str(" · SUSTAINER");
                }
                if !motors.is_empty() {
                    name.push_str(&format!(" · {}", motors.join(" + ")));
                }
                (s.fore_station as f32, s.aft_station as f32, name)
            })
            .collect();
        let label_w = |name: &str| name.chars().count() as f32 * TEXT_LABEL * 0.62 + STAGE_PAD;
        let label_h = TEXT_LABEL + 2.0 * STAGE_PAD;
        let spans: Vec<(f32, f32)> = named.iter().map(|(fore, aft, _)| (self.axis(*fore, size).y, self.axis(*aft, size).y)).collect();
        let tracked = named.iter().zip(&spans).all(|(_, (y0, y1))| y1 - y0 >= label_h);
        let right = self.stages.iter().flat_map(|s| [s.fore_station, s.aft_station]).map(|z| self.axis(z as f32, size).x).fold(f32::MIN, f32::max);
        let widest = named.iter().map(|(_, _, name)| label_w(name)).fold(0.0, f32::max);

        let (spans, x) = if tracked {
            (spans, right + stage_row)
        } else {
            let total = label_h * named.len() as f32;
            let mut y = (size.height - total) / 2.0;
            let mut order: Vec<usize> = (0..named.len()).collect();
            order.sort_by(|a, b| named[*a].0.total_cmp(&named[*b].0));
            let mut fixed = vec![(0.0, 0.0); named.len()];
            for i in order {
                fixed[i] = (y, y + label_h);
                y += label_h;
            }
            (fixed, size.width - STAGE_STRIP_EDGE - widest)
        };
        if !tracked {
            let (top, bottom) = spans.iter().fold((f32::MAX, f32::MIN), |(l, r), (y0, y1)| (l.min(*y0), r.max(*y1)));
            frame.fill_rectangle(Point::new(x - 9.0, top - 6.0), Size::new(widest + 22.0, bottom - top + 12.0), t.bg_000.scale_alpha(0.82));
        }
        for ((_, _, name), (y0, y1)) in named.into_iter().zip(spans) {
            let bracket = Path::new(|b| {
                b.move_to(Point::new(x - 5.0, y0 + 1.0));
                b.line_to(Point::new(x, y0 + 1.0));
                b.line_to(Point::new(x, y1 - 1.0));
                b.line_to(Point::new(x - 5.0, y1 - 1.0));
            });
            frame.stroke(&bracket, Stroke::default().with_color(t.ink_faint).with_width(1.0));
            label(frame, name, Point::new(x + 7.0, (y0 + y1) / 2.0), t.ink_muted, alignment::Horizontal::Left, alignment::Vertical::Center);
        }
    }

    /// CG and CP glyphs right of the body, preview ghosts, and the stability-margin bracket.
    fn draw_balance(&self, frame: &mut Frame, t: &Tokens, size: Size, body: f32) {
        let fade = self.fade();
        let Some((cg, cp, margin)) = self.balance.filter(|_| fade > 0.02) else {
            return;
        };
        let g = self.glyphs(size, cg, cp);
        if let Some((gcg, gcp)) = self.ghost {
            self.draw_balance_ghost(frame, t, size, body, fade, (gcg, cg), (gcp, cp));
        }
        for (z, mark, color, is_cp) in [(cg as f32, g.cg, t.cg.scale_alpha(fade), false), (cp as f32, g.cp, t.cp.scale_alpha(fade), true)] {
            if !mark.pinned() {
                let from = Point::new(self.axis(z, size).x + self.radius_px(z, size).max(body * 0.2), mark.at.y);
                frame.stroke(&Path::line(from, Point::new(mark.shown.x - GLYPH_R, mark.shown.y)), dotted(color.scale_alpha(0.7)));
            }
            if is_cp {
                cp_glyph(frame, mark.shown, color, t.bg_000.scale_alpha(fade));
            } else {
                cg_glyph(frame, mark.shown, color, t.bg_000.scale_alpha(fade));
            }
            if let Some(dir) = mark.towards() {
                pointer(frame, mark.shown, dir, color);
            }
        }
        let color = margin_color(t, self.rocket.stability_bands(), margin).scale_alpha(fade);
        let x = g.bracket_x;
        let bracket = Path::new(|p| {
            p.move_to(Point::new(x - 5.0, g.cg.shown.y));
            p.line_to(Point::new(x, g.cg.shown.y));
            p.line_to(Point::new(x, g.cp.shown.y));
            p.line_to(Point::new(x - 5.0, g.cp.shown.y));
        });
        frame.stroke(&bracket, Stroke::default().with_color(color).with_width(1.5));
    }

    /// Faint committed CG/CP glyphs joined to the previewed positions during a live edit.
    #[allow(clippy::too_many_arguments)]
    fn draw_balance_ghost(&self, frame: &mut Frame, t: &Tokens, size: Size, body: f32, fade: f32, cg: (f64, f64), cp: (f64, f64)) {
        let (_, glyph_row) = self.rows(size);
        let floor = self.glyph_floor(size);
        for (z, now, color, is_cp) in [(cg.0, cg.1, t.cg, false), (cp.0, cp.1, t.cp, true)] {
            if (z - now).abs() < 1e-9 {
                continue;
            }
            let (from, to) = (self.axis(z as f32, size), self.axis(now as f32, size));
            let faint = color.scale_alpha(0.45 * fade);
            let g0 = pin(size, Point::new((from.x + glyph_row).max(floor), from.y)).shown;
            let g1 = pin(size, Point::new((to.x + glyph_row).max(floor), to.y)).shown;
            let r = self.radius_px(z as f32, size).max(body * 0.2);
            let thin = Stroke::default().with_color(faint).with_width(1.0);
            frame.stroke(&Path::line(Point::new(from.x + r, from.y), Point::new(g0.x - GLYPH_R, g0.y)), thin);
            let lead = GLYPH_R.copysign(g1.y - g0.y);
            frame.stroke(&Path::line(Point::new(g0.x, g0.y + lead), Point::new(g1.x, g1.y - lead)), thin);
            if is_cp {
                cp_glyph(frame, g0, faint, t.bg_000.scale_alpha(fade));
            } else {
                cg_glyph(frame, g0, faint, t.bg_000.scale_alpha(fade));
            }
        }
    }
}

fn dotted(color: iced::Color) -> Stroke<'static> {
    Stroke { line_dash: LineDash { segments: &[2.0, 3.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

fn dashed(color: iced::Color) -> Stroke<'static> {
    Stroke { line_dash: LineDash { segments: &[5.0, 3.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

fn label(frame: &mut Frame, content: String, at: Point, color: iced::Color, align: alignment::Horizontal, valign: alignment::Vertical) {
    frame.fill_text(Text { content, position: at, color, size: TEXT_LABEL.into(), font: MONO, align_x: align.into(), align_y: valign, ..Text::default() });
}

/// The arrow beside a glyph pinned to the viewport's edge, pointing along unit `dir` to where the marker really is.
fn pointer(frame: &mut Frame, c: Point, dir: Vector, color: iced::Color) {
    let perp = Vector::new(-dir.y, dir.x);
    let (tip, base) = (c + dir * (GLYPH_R + ARROW), c + dir * (GLYPH_R + 2.0));
    let head = Path::new(|b| {
        b.move_to(tip);
        b.line_to(base + perp * 3.5);
        b.line_to(base - perp * 3.5);
        b.close();
    });
    frame.fill(&head, color);
}

fn diamond(c: Point, half: f32) -> Path {
    Path::new(|b| {
        b.move_to(Point::new(c.x, c.y - half));
        b.line_to(Point::new(c.x + half, c.y));
        b.line_to(Point::new(c.x, c.y + half));
        b.line_to(Point::new(c.x - half, c.y));
        b.close();
    })
}
