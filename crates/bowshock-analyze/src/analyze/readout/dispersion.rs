//! The Monte Carlo summary panel.

use std::collections::HashSet;

use bowshock_app_core::aero::{Data, Output, Spread};
use bowshock_model::ConfigId;
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::plot::SeriesColor;

use super::{config_color, Readout, Row, Section, Tag};

/// The accordion names of the Monte Carlo's sections: one landing and one apogee per configuration, then one per other piece.
const LANDING_IDS: [&str; 4] = ["landing", "landing_2", "landing_3", "landing_4"];
const APOGEE_IDS: [&str; 4] = ["apogee", "apogee_2", "apogee_3", "apogee_4"];
const PIECE_IDS: [&str; 6] = ["piece", "piece_2", "piece_3", "piece_4", "piece_5", "piece_6"];

fn distance(m: f64, units: UnitSystem) -> (String, String) {
    let (v, u) = ui::readout(m, Quantity::Altitude, units);
    (v, u.to_string())
}

pub(super) fn dispersion(out: &Output, units: UnitSystem, hidden: &HashSet<ConfigId>) -> Readout {
    let len = |m: f64| distance(m, units);
    let multi = out.runs.len() > 1;
    let mut sections = Vec::new();
    let mut pieces = 0;
    for (i, run) in out.runs.iter().enumerate() {
        if hidden.contains(&run.id) {
            continue;
        }
        let Data::Dispersion(Some(d)) = &run.data else { continue };
        let name = |what: &str| if multi { format!("{what} · {}", run.name) } else { what.to_string() };
        let swatch = multi.then(|| config_color(i));
        // The main flight's landing, then each other piece's.
        sections.push(landing(LANDING_IDS[i.min(3)], name("Landing"), &(&d.stats).into(), Some(d.nominal_landing), swatch, units));
        for b in &d.bodies {
            sections.push(landing(PIECE_IDS[pieces.min(PIECE_IDS.len() - 1)], name(&format!("Landing · {}", b.name)), &b.spread, None, swatch, units));
            pieces += 1;
        }
        let (am, au) = len(d.stats.apogee_mean);
        let (asd, _) = len(d.stats.apogee_std);
        let (amin, _) = len(d.stats.apogee_min);
        let (amax, _) = len(d.stats.apogee_max);
        let mut mean = Row::new("Mean", am.clone(), au.clone()).big();
        if let Some(c) = swatch {
            mean = mean.swatch(c);
        }
        sections.push(Section::new(
            APOGEE_IDS[i.min(3)],
            name("Apogee"),
            format!("{am} {au}"),
            vec![mean, Row::new("σ", asd, au.clone()), Row::new("Min", amin, au.clone()), Row::new("Max", amax, au)],
        ));
    }
    if sections.is_empty() {
        sections.push(Section::new("landing", "Dispersion", "", vec![Row::new("No motor", "—", "")]));
    }
    Readout { heading: "Summary", cursor: String::new(), sections }
}

/// The section `title` of a landing spread: mean distance and bearing from the pad, the nominal flight's landing (the one the map
/// labels), CEP, the 1-sigma ellipse and the east / north deviations, in `units`.
fn landing(id: &'static str, title: String, s: &Spread, nominal: Option<[f64; 2]>, swatch: Option<SeriesColor>, units: UnitSystem) -> Section {
    let len = |m: f64| distance(m, units);
    let bearing = |[e, n]: [f64; 2]| (90.0 - n.atan2(e).to_degrees()).rem_euclid(360.0);
    let (dv, du) = len(s.mean[0].hypot(s.mean[1]));
    let (cep, cu) = len(s.cep50);
    let (major, mu) = len(s.ellipse_major);
    let (minor, _) = len(s.ellipse_minor);
    let (sde, _) = len(s.std[0]);
    let (sdn, _) = len(s.std[1]);
    let mut mean = Row::new("Mean distance", dv.clone(), du.clone()).big();
    if let Some(c) = swatch {
        mean = mean.swatch(c);
    }
    let mut rows = vec![mean, Row::new("Bearing", format!("{:.0}", bearing(s.mean)), "°")];
    if let Some(n) = nominal {
        let (nv, nu) = len(n[0].hypot(n[1]));
        rows.push(Row::new("Nominal flight", nv, nu).tag(Tag::Plain(format!("{:.0}°", bearing(n)))));
    }
    rows.extend([
        Row::new("CEP 50 %", cep, cu),
        Row::new("Ellipse major", major, mu.clone()),
        Row::new("Ellipse minor", minor, mu),
        Row::new("σ east / north", format!("{sde} / {sdn}"), ""),
    ]);
    Section::new(id, title, format!("{dv} {du} mean"), rows)
}
