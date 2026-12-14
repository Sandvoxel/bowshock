//! The output as a table (view and CSV) and as headline text.

use bowshock_model::ConfigId;
use bowshock_ui::units::{Quantity, UnitSystem};

use super::{AltitudeCurve, Analysis, Data, Method, Output, Run};

/// A table of the output's numbers: the table view and the CSV share it.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Column headings (with units).
    pub headers: Vec<String>,
    /// Rows of preformatted cells.
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// The table as CSV (comma-separated, headings first, cells quoted when they contain a comma).
    pub fn csv(&self) -> String {
        let cell = |s: &String| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
        let line = |cells: &[String]| cells.iter().map(cell).collect::<Vec<_>>().join(",");
        let mut out = line(&self.headers);
        for row in &self.rows {
            out.push('\n');
            out.push_str(&line(row));
        }
        out.push('\n');
        out
    }
}

fn s(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

impl Output {
    /// Whether the margin, CP and `CNα` come from the 3D Euler solve (the labels then say `· CFD (3D)`).
    #[cfg(feature = "cfd")]
    pub fn lift_3d(&self) -> bool {
        self.cfd.as_ref().is_some_and(|c| c.lift.is_some())
    }

    /// The finished request's sample count and sweep conditions for `run`.
    pub fn points_text(&self, run: &Run) -> String {
        let n = match &run.data {
            #[cfg(feature = "cfd")]
            Data::Mach(p) => self.cfd.as_ref().map_or(p.len(), |c| c.nodes),
            #[cfg(not(feature = "cfd"))]
            Data::Mach(p) => p.len(),
            Data::Altitude(c) => c.first().map_or(0, |c| c.points.len()),
            Data::Alpha(p) => p.len(),
            Data::Flutter(f) => f.as_ref().map_or(0, |f| f.trace.points.len()),
            Data::Dispersion(d) => d.as_ref().map_or(0, |d| d.landings.len()),
        };
        match self.analysis {
            Analysis::Aerodynamics | Analysis::Drag => {
                let aoa = if self.method == Method::Barrowman { 0.0 } else { self.conditions.alpha.to_degrees() };
                format!("{n} Mach points at α {aoa:.1}°")
            }
            Analysis::Altitude => {
                let curves = if let Data::Altitude(c) = &run.data { c.len() } else { 0 };
                let aoa = self.conditions.alpha.to_degrees();
                format!("{n} Mach points × {curves} altitudes at α {aoa:.1}°")
            }
            Analysis::Stability => format!("{n} AoA points at Mach {:.2}", self.conditions.mach_fixed),
            Analysis::Flutter => format!("{n} flight samples"),
            Analysis::Dispersion => format!("{n} runs per flight"),
            Analysis::Optimize => String::new(),
        }
    }

    /// The numbers in display units, limited to one configuration when `solo` is set.
    pub fn table(&self, units: UnitSystem, solo: Option<ConfigId>) -> Table {
        let runs = self.runs.iter().filter(|r| solo.is_none_or(|id| id == r.id));
        let q = |quantity: Quantity, si: f64, extra: usize| {
            let unit = quantity.unit_for(units);
            format!("{:.*}", unit.decimals + extra, unit.from_si(si))
        };
        let sym = |quantity: Quantity| quantity.unit_for(units).symbol;
        let mut rows = Vec::new();
        let headers: Vec<String> = match self.analysis {
            Analysis::Aerodynamics | Analysis::Drag => {
                for run in runs {
                    let Data::Mach(points) = &run.data else { continue };
                    let cg = run.cg(self.conditions.burnout);
                    for p in points {
                        let other = p.drag.protuberances;
                        rows.push(vec![
                            run.name.clone(),
                            s(p.mach, 3),
                            s(p.margin_cal, 3),
                            q(Quantity::Length, p.cp, 1),
                            q(Quantity::Length, cg, 1),
                            s(p.cn_alpha, 3),
                            s(p.cmq, 3),
                            s(p.drag.total, 3),
                            s(p.drag.friction, 3),
                            s(p.drag.pressure, 3),
                            s(p.drag.base, 3),
                            s(p.drag.fins, 3),
                            s(other, 3),
                        ]);
                    }
                }
                let length = sym(Quantity::Length);
                vec![
                    "Configuration".to_string(),
                    "Mach".to_string(),
                    "Margin (cal)".to_string(),
                    format!("CP ({length})"),
                    format!("CG ({length})"),
                    "CNa (/rad)".to_string(),
                    "Cmq (/rad)".to_string(),
                    "Cd".to_string(),
                    "Cd skin".to_string(),
                    "Cd press".to_string(),
                    "Cd base".to_string(),
                    "Cd fins".to_string(),
                    "Cd other".to_string(),
                ]
            }
            Analysis::Altitude => return Self::altitude_table(units, runs),
            Analysis::Stability => {
                for run in runs {
                    let Data::Alpha(points) = &run.data else { continue };
                    let cg = run.cg(self.conditions.burnout);
                    for p in points {
                        rows.push(vec![
                            run.name.clone(),
                            s(p.alpha.to_degrees(), 2),
                            s(p.margin_cal, 3),
                            q(Quantity::Length, p.cp, 1),
                            q(Quantity::Length, cg, 1),
                            s(p.cn_alpha, 3),
                            s(p.cn, 4),
                            s(-p.cn * p.margin_cal, 4),
                            s(p.drag.total, 4),
                        ]);
                    }
                }
                let length = sym(Quantity::Length);
                vec![
                    "Configuration".to_string(),
                    "AoA (deg)".to_string(),
                    "Margin (cal)".to_string(),
                    format!("CP ({length})"),
                    format!("CG ({length})"),
                    "CNa (/rad)".to_string(),
                    "CN".to_string(),
                    "Cm".to_string(),
                    "Cd".to_string(),
                ]
            }
            Analysis::Flutter => {
                for run in runs {
                    let Data::Flutter(Some(f)) = &run.data else { continue };
                    for p in &f.trace.points {
                        let m = p.margin();
                        rows.push(vec![
                            run.name.clone(),
                            s(p.t, 2),
                            q(Quantity::Altitude, p.altitude, 0),
                            q(Quantity::Velocity, p.speed, 0),
                            s(p.mach, 3),
                            q(Quantity::Velocity, p.flutter_velocity, 0),
                            if m.is_finite() { s(m, 2) } else { "-".to_string() },
                            f.stocks[p.governing.min(f.stocks.len() - 1)].name.clone(),
                        ]);
                    }
                }
                vec![
                    "Configuration".to_string(),
                    "Time (s)".to_string(),
                    format!("Altitude ({})", sym(Quantity::Altitude)),
                    format!("Velocity ({})", sym(Quantity::Velocity)),
                    "Mach".to_string(),
                    format!("Flutter velocity ({})", sym(Quantity::Velocity)),
                    "Flutter margin".to_string(),
                    "Governing fin set".to_string(),
                ]
            }
            Analysis::Dispersion => {
                for run in runs {
                    let Data::Dispersion(Some(d)) = &run.data else { continue };
                    for (landing, apogee) in d.landings.iter().zip(&d.apogees) {
                        rows.push(vec![
                            run.name.clone(),
                            q(Quantity::Altitude, landing[0], 1),
                            q(Quantity::Altitude, landing[1], 1),
                            q(Quantity::Altitude, *apogee, 1),
                        ]);
                    }
                }
                vec![
                    "Flight".to_string(),
                    format!("Landing east ({})", sym(Quantity::Altitude)),
                    format!("Landing north ({})", sym(Quantity::Altitude)),
                    format!("Apogee ({})", sym(Quantity::Altitude)),
                ]
            }
            Analysis::Optimize => Vec::new(),
        };
        Table { headers, rows }
    }
}

/// How an altitude reads in a heading or a legend: `3000 m` (`9843 ft`), the launch site as `site 1400 m`.
pub fn altitude_label(curve: &AltitudeCurve, units: UnitSystem) -> String {
    let unit = Quantity::Altitude.unit_for(units);
    let at = format!("{:.0} {}", unit.from_si(curve.altitude), unit.symbol);
    if curve.site {
        format!("site {at}")
    } else {
        at
    }
}

impl Output {
    /// The Altitude analysis as a Mach × altitude table: a column per altitude for Cd power-off, Cd power-on (when any run has a motor),
    /// `CNα` and the CP station. Cells of a curve a configuration lacks are blank.
    fn altitude_table<'a>(units: UnitSystem, runs: impl Iterator<Item = &'a Run> + Clone) -> Table {
        let unit = Quantity::Length.unit_for(units);
        fn curves(run: &Run) -> &[AltitudeCurve] {
            match &run.data {
                Data::Altitude(c) => c.as_slice(),
                _ => &[],
            }
        }
        // The altitudes of every run, lowest first, the launch site after a standard altitude it equals.
        let mut columns: Vec<&AltitudeCurve> = Vec::new();
        for c in runs.clone().flat_map(curves) {
            if !columns.iter().any(|k| k.site == c.site && (k.altitude - c.altitude).abs() < 1e-6) {
                columns.push(c);
            }
        }
        columns.sort_by(|a, b| a.altitude.total_cmp(&b.altitude).then(a.site.cmp(&b.site)));
        let any_power_on = runs.clone().flat_map(curves).any(|c| c.cd_power_on.is_some());
        let mut headers = vec!["Configuration".to_string(), "Mach".to_string()];
        let mut group = |name: String| headers.extend(columns.iter().map(|c| format!("{name} @ {}", altitude_label(c, units))));
        group("Cd power-off".to_string());
        if any_power_on {
            group("Cd power-on".to_string());
        }
        group("CNa (/rad)".to_string());
        group(format!("Xcp ({})", unit.symbol));
        let mut rows = Vec::new();
        for run in runs {
            let mine = curves(run);
            let at = |c: &AltitudeCurve| mine.iter().find(|m| m.site == c.site && (m.altitude - c.altitude).abs() < 1e-6);
            let Some(first) = mine.first() else { continue };
            for i in 0..first.points.len() {
                let mut row = vec![run.name.clone(), s(first.points[i].mach, 3)];
                let mut cells = |f: &dyn Fn(&AltitudeCurve) -> Option<String>| row.extend(columns.iter().map(|c| at(c).and_then(f).unwrap_or_default()));
                cells(&|c| Some(s(c.points[i].drag.total, 4)));
                if any_power_on {
                    cells(&|c| c.cd_power_on.as_ref().map(|v| s(v[i], 4)));
                }
                cells(&|c| Some(s(c.points[i].cn_alpha, 3)));
                cells(&|c| Some(format!("{:.*}", unit.decimals + 1, unit.from_si(c.points[i].cp))));
                rows.push(row);
            }
        }
        Table { headers, rows }
    }
}
