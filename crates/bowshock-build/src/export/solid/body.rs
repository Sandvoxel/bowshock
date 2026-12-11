//! Printable pieces of a nose cone or transition: shoulders, joins, eye-bolt holes, bed-height splits.

use super::*;

/// A piecewise linear curve of `(radius, u)` with `u` increasing: the bore of a body seen from one of its ends (`u` the distance in
/// from that end).
struct Curve(Vec<(f64, f64)>);

impl Curve {
    fn last_u(&self) -> f64 {
        self.0.last().map_or(0.0, |p| p.1)
    }

    /// The radius at `u` (the curve's ends beyond it).
    fn eval(&self, u: f64) -> f64 {
        let pts = &self.0;
        if u <= pts[0].1 {
            return pts[0].0;
        }
        for w in pts.windows(2) {
            if u <= w[1].1 {
                let t = if w[1].1 > w[0].1 { (u - w[0].1) / (w[1].1 - w[0].1) } else { 0.0 };
                return w[0].0 + t * (w[1].0 - w[0].0);
            }
        }
        pts[pts.len() - 1].0
    }

    /// The samples strictly between `u0` and `u1`, in order.
    fn between(&self, u0: f64, u1: f64) -> Vec<(f64, f64)> {
        self.0.iter().copied().filter(|p| p.1 > u0 + 1e-9 && p.1 < u1 - 1e-9).collect()
    }
}

/// A shoulder as printed, mm: outer and inner radius (0 for a solid one) and length.
#[derive(Clone, Copy, Debug)]
struct Shoulder {
    ro: f64,
    ri: f64,
    len: f64,
}

/// The loop of a shoulder in the `(radius, u)` plane (`u` runs into the body, the shoulder is at `u < 0`) from its outer wall at the
/// body's end face to the point `(radius, target)` where its bore leaves it; with the eye-bolt hole the base is a plate `tp` thick.
fn shoulder_loop(s: Shoulder, hole: Option<f64>, tp: f64, target: f64) -> (Vec<(f64, f64)>, f64) {
    let mut pts = vec![(s.ro, 0.0), (s.ro, -s.len)];
    match (s.ri > 0.0, hole) {
        (true, None) => pts.push((s.ri, -s.len)),
        (true, Some(h)) => pts.extend([(h, -s.len), (h, -s.len + tp), (s.ri, -s.len + tp)]),
        (false, None) => pts.push((0.0, -s.len)),
        (false, Some(h)) => pts.push((h, -s.len)),
    }
    let r0 = if s.ri > 0.0 { s.ri } else { hole.unwrap_or(0.0) };
    pts.push((r0, target));
    (pts, r0)
}

/// Where the 45° line from `(r0, t)` that opens outwards as it runs into the body meets the bore: `(radius, u)`; `None` where it
/// never does.
fn cone_hit(bore: &Curve, r0: f64, t: f64) -> Option<(f64, f64)> {
    let span = bore.last_u() - t;
    if span <= 0.0 {
        return None;
    }
    let f = |s: f64| bore.eval(t + s) - (r0 + s);
    if f(0.0) <= 0.0 {
        return None;
    }
    let steps = 4000;
    let mut lo = 0.0;
    for i in 1..=steps {
        let s = span * i as f64 / steps as f64;
        if f(s) <= 0.0 {
            let mut hi = s;
            for _ in 0..60 {
                let mid = (lo + hi) / 2.0;
                if f(mid) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let u = t + hi;
            return Some((bore.eval(u), u));
        }
        lo = s;
    }
    None
}

/// What the printed body does at one of its ends: the loop from the end's outer corner to the bore (the corner itself is already
/// in the loop) and the `u` at which it meets the bore.
struct End {
    path: Vec<(f64, f64)>,
    u_cut: f64,
}

/// Everything a build of one end needs.
struct EndSpec<'a> {
    shoulder: Option<Shoulder>,
    hole: Option<f64>,
    plate: f64,
    ring: f64,
    joint: Joint,
    bore: &'a Curve,
}

/// The ring that joins a one-piece body to its shoulder: a plate `ring` thick, or a funnel at 45°, from the shoulder's bore out to
/// the body's wall; none where the shoulder's wall already touches the body's.
fn joined_end(e: &EndSpec) -> Result<End, String> {
    let b0 = e.bore.eval(0.0);
    let Some(s) = e.shoulder else { return Ok(End { path: vec![(b0, 0.0)], u_cut: 0.0 }) };
    if s.ro >= b0 - 1e-6 || b0 <= 0.0 {
        let (mut path, _) = shoulder_loop(s, e.hole, e.plate, 0.0);
        path.push((b0, 0.0));
        return Ok(End { path, u_cut: 0.0 });
    }
    let (mut path, r0) = shoulder_loop(s, e.hole, e.plate, e.ring);
    if e.bore.eval(e.ring) <= r0 + 1e-6 {
        return Err("the ring is too thick for the body".to_string());
    }
    let (at, u) = match e.joint {
        Joint::Cone => cone_hit(e.bore, r0, e.ring).unwrap_or((e.bore.eval(e.ring), e.ring)),
        Joint::Flat => (e.bore.eval(e.ring), e.ring),
    };
    path.push((at, u));
    Ok(End { path, u_cut: u })
}

/// The loop of a shoulder printed apart: the tube, and where the body's bore leaves room, a lip that slides into the body's base
/// (the ring of [`joined_end`] cut at the body's bore). `(radius, u)`, the shoulder at `u < 0`.
fn shoulder_piece(e: &EndSpec) -> Result<Vec<(f64, f64)>, String> {
    let s = e.shoulder.ok_or("no shoulder")?;
    let b0 = e.bore.eval(0.0);
    if s.ri >= b0 - 1e-6 || b0 <= 0.0 {
        return Ok(shoulder_loop(s, e.hole, e.plate, 0.0).0);
    }
    let (mut path, r0) = shoulder_loop(s, e.hole, e.plate, e.ring);
    if e.bore.eval(e.ring) <= r0 + 1e-6 {
        return Err("the lip is too thick for the body".to_string());
    }
    let (at, u) = match e.joint {
        Joint::Cone => cone_hit(e.bore, r0, e.ring).unwrap_or((e.bore.eval(e.ring), e.ring)),
        Joint::Flat => (e.bore.eval(e.ring), e.ring),
    };
    path.push((at, u));
    path.extend(e.bore.between(0.0, u).into_iter().rev());
    path.push((b0, 0.0));
    Ok(path)
}

/// Keeps the part of the closed `poly` of `(radius, z)` points inside `lo <= z <= hi` (Sutherland–Hodgman). The material at any z
/// of these profiles is one interval, so the cut is one loop.
fn clip(poly: &[(f64, f64)], lo: f64, hi: f64) -> Vec<(f64, f64)> {
    let pass = |input: Vec<(f64, f64)>, keep: &dyn Fn(f64) -> bool, plane: f64| -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for i in 0..input.len() {
            let (a, b) = (input[i], input[(i + 1) % input.len()]);
            let at = |a: (f64, f64), b: (f64, f64)| {
                let t = (plane - a.1) / (b.1 - a.1);
                (a.0 + t * (b.0 - a.0), plane)
            };
            match (keep(a.1), keep(b.1)) {
                (true, true) => out.push(b),
                (true, false) => out.push(at(a, b)),
                (false, true) => {
                    out.push(at(a, b));
                    out.push(b);
                }
                (false, false) => {}
            }
        }
        out
    };
    let cut = pass(poly.to_vec(), &|z| z >= lo, lo);
    pass(cut, &|z| z <= hi, hi)
}

/// What a profile is printed as: the loop in the design frame (`z` from the body's fore face, the tip at 0) and whether the print
/// frame turns it over (so the aft end is down).
pub(super) struct Shape {
    pub(super) label: &'static str,
    pub(super) poly: Vec<(f64, f64)>,
    pub(super) flip: bool,
}

/// The loops a nose cone or transition is printed as, in the design frame.
pub(super) fn body_shapes(rocket: &Rocket, id: PartId, opts: &PrintOptions) -> Result<Vec<Shape>, String> {
    let part = rocket.part(id).ok_or("no such part")?;
    let nose = match part.kind {
        PartKind::NoseCone { .. } => true,
        PartKind::Transition { .. } => false,
        _ => return Err("only a nose cone or a transition is printed as a body".to_string()),
    };
    let mm = 1000.0;
    let length = part.kind.length() * mm;
    let wall = opts.wall.unwrap_or(part.thickness) * mm;
    if !wall.is_finite() || wall <= 0.0 {
        return Err("the wall needs a thickness".to_string());
    }
    let mut outer: Vec<(f64, f64)> = part.kind.profile().iter().map(|&(z, r)| (r * mm, z * mm)).collect();
    let widest = outer.iter().map(|p| p.0).fold(0.0, f64::max);
    let solid = opts.solid || (nose && widest <= wall);
    let open = nose && !solid && opts.open_tip;

    let bore: Vec<(f64, f64)> = if solid {
        vec![(0.0, outer[0].1), (0.0, length)]
    } else if open {
        let cut = wall + wall / 2.0;
        let i = outer.iter().position(|p| p.0 >= cut).ok_or("the nose is too small for an open tip")?;
        let (a, b) = (outer[i.saturating_sub(1)], outer[i]);
        let t = if b.0 > a.0 { (cut - a.0) / (b.0 - a.0) } else { 0.0 };
        let start = (cut, a.1 + t * (b.1 - a.1));
        outer.splice(..i, [start]);
        outer.iter().map(|&(r, z)| (r - wall, z)).collect()
    } else if nose {
        let i = outer.iter().position(|p| p.0 > wall).ok_or("the nose is too small to be hollow")?;
        let (a, b) = (outer[i - 1], outer[i]);
        let t = (wall - a.0) / (b.0 - a.0);
        let mut bore = vec![(0.0, a.1 + t * (b.1 - a.1))];
        bore.extend(outer[i..].iter().map(|&(r, z)| (r - wall, z)));
        bore
    } else {
        if outer.iter().any(|p| p.0 - wall < MIN_BORE) {
            return Err("the wall leaves no opening: make it thinner or print the part solid".to_string());
        }
        outer.iter().map(|&(r, z)| (r - wall, z)).collect()
    };
    let aft_curve = Curve(bore.iter().rev().map(|&(r, z)| (r, length - z)).collect());
    let fore_curve = Curve(bore.iter().map(|&(r, z)| (r, z - outer[0].1)).collect());

    let ring = opts.ring.map_or(wall, |t| t * mm);
    if !ring.is_finite() || ring <= 0.0 {
        return Err("the ring needs a thickness".to_string());
    }
    let plate = wall;
    let shoulder = |aft: bool| -> Option<Shoulder> {
        let sh = rocket.shoulder(id, aft).filter(|s| s.is_some())?;
        let end_r = if aft { outer[outer.len() - 1].0 } else { outer[0].0 };
        let ro = (rocket.shoulder_diameter(id, aft)? * mm / 2.0).min(end_r);
        let thickness = opts.wall.map_or(sh.thickness * mm, |w| w * mm);
        let ri = if solid || ro - thickness <= 0.05 { 0.0 } else { ro - thickness };
        Some(Shoulder { ro, ri, len: sh.length * mm })
    };
    let (aft_shoulder, fore_shoulder) = (shoulder(true), if nose { None } else { shoulder(false) });
    let hole = match (opts.eyebolt, aft_shoulder) {
        (Some(d), Some(s)) => {
            let h = d * mm / 2.0;
            if !h.is_finite() || h <= 0.0 || h > (if s.ri > 0.0 { s.ri } else { s.ro }) - 0.1 {
                return Err("the eye-bolt hole does not fit the shoulder".to_string());
            }
            if s.ri > 0.0 && s.len <= wall {
                return Err("the shoulder is too short for a base plate".to_string());
            }
            Some(h)
        }
        _ => None,
    };
    let joint = opts.joint;
    fn spec(shoulder: Option<Shoulder>, hole: Option<f64>, (plate, ring, joint): (f64, f64, Joint), bore: &Curve) -> EndSpec<'_> {
        EndSpec { shoulder, hole, plate, ring, joint, bore }
    }
    let dims = (plate, ring, joint);

    let mut shapes = Vec::new();
    let two = opts.pieces == Pieces::Two && (aft_shoulder.is_some() || fore_shoulder.is_some());
    let end_of = |s: Option<Shoulder>, hole, bore: &Curve| -> Result<End, String> {
        if two {
            Ok(End { path: vec![(bore.eval(0.0), 0.0)], u_cut: 0.0 })
        } else {
            joined_end(&spec(s, hole, dims, bore))
        }
    };
    let aft = end_of(aft_shoulder, hole, &aft_curve)?;
    let fore = if nose { None } else { Some(end_of(fore_shoulder, None, &fore_curve)?) };
    let mut body: Vec<(f64, f64)> = outer.clone();
    body.extend(aft.path.iter().map(|&(r, u)| (r, length - u)));
    let (z_hi, z_lo) = (length - aft.u_cut, fore.as_ref().map_or(f64::NEG_INFINITY, |f| outer[0].1 + f.u_cut));
    body.extend(bore.iter().rev().copied().filter(|p| p.1 < z_hi - 1e-9 && p.1 > z_lo + 1e-9));
    if let Some(f) = &fore {
        body.extend(f.path.iter().rev().map(|&(r, u)| (r, outer[0].1 + u)));
    }
    shapes.push(Shape {
        label: if two {
            if nose {
                "nose"
            } else {
                "body"
            }
        } else {
            ""
        },
        poly: body,
        flip: true,
    });
    if two {
        let both = aft_shoulder.is_some() && fore_shoulder.is_some();
        if aft_shoulder.is_some() {
            let poly = shoulder_piece(&spec(aft_shoulder, hole, dims, &aft_curve))?;
            shapes.push(Shape {
                label: if both { "shoulder-aft" } else { "shoulder" },
                poly: poly.iter().map(|&(r, u)| (r, length - u)).collect(),
                flip: true,
            });
        }
        if fore_shoulder.is_some() {
            let poly = shoulder_piece(&spec(fore_shoulder, None, dims, &fore_curve))?;
            shapes.push(Shape {
                label: if both { "shoulder-fore" } else { "shoulder" },
                poly: poly.iter().map(|&(r, u)| (r, outer[0].1 + u)).collect(),
                flip: false,
            });
        }
    }
    Ok(shapes)
}

/// The pieces a nose cone or transition is exported as, each in the print frame. Which pieces, and how each is built, come from
/// `opts` (see [`PrintOptions`]); a part taller than `opts.bed` is split into equal pieces no taller than the bed.
pub fn body_pieces(rocket: &Rocket, id: PartId, opts: &PrintOptions) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    for shape in body_shapes(rocket, id, opts)? {
        let (lo, hi) = shape.poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, p| (m.0.min(p.1), m.1.max(p.1)));
        let bed = opts.bed.map(|b| b * 1000.0).filter(|b| *b > 0.0);
        let count = bed.map_or(1, |b| ((hi - lo) / b - 1e-9).ceil().max(1.0) as usize);
        if bed.is_some_and(|b| b < 1.0) {
            return Err("the print bed is too low".to_string());
        }
        for k in 0..count {
            let poly = if count == 1 {
                shape.poly.clone()
            } else {
                clip(&shape.poly, lo + (hi - lo) * k as f64 / count as f64, lo + (hi - lo) * (k + 1) as f64 / count as f64)
            };
            let mut mesh = lathe(&poly);
            if mesh.triangles.is_empty() {
                return Err("the part has no solid to print".to_string());
            }
            if shape.flip {
                mesh.flip_axis();
            }
            mesh.move_to_origin();
            // The same turn and shift, for the loop the mesh was turned from.
            let height = |z: f64| if shape.flip { -z } else { z };
            let low = poly.iter().map(|p| height(p.1)).fold(f64::INFINITY, f64::min);
            let section = Section { profile: poly.iter().map(|&(r, z)| (r, height(z) - low)).collect(), radius: poly.iter().map(|p| p.0).fold(0.0, f64::max) };
            let label = match (shape.label.is_empty(), count) {
                (true, 1) => String::new(),
                (true, _) => format!("{}", k + 1),
                (false, 1) => shape.label.to_string(),
                (false, _) => format!("{}-{}", shape.label, k + 1),
            };
            out.push(Piece { label, mesh, section: Some(section) });
        }
    }
    Ok(out)
}
