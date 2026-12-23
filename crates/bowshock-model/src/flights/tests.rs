use super::conditions::{MAX_LAUNCH_ANGLE, MAX_WIND_LEVELS};
use super::plots::MAX_PLOT_VIEWS;
use super::{
    example_flights, sanitized_levels, AirStart, Conditions, FlightDef, FlightMotor, Location, PlotLayout, PlotPanel, PlotView, PlotX, Provenance, SiteCopy,
    SiteOrigin, SourceKind, Turbulence, ValueSource, WindLevel, MAX_PLOT_PANELS,
};
use crate::config::MotorRef;
use crate::rocket::Rocket;

#[test]
fn wind_levels_location_and_air_start_are_brought_into_range() {
    let level = |altitude: f64, speed: f64| WindLevel { altitude, speed, from: -1.0 };
    let c = Conditions {
        wind_levels: vec![level(2000.0, 10.0), level(f64::NAN, 1.0), level(0.0, -3.0), level(2000.0, 12.0), level(500.0, 5.0)],
        location: Some(Location { latitude: 95.0, longitude: 190.0 }),
        air_start: Some(AirStart { altitude: -5.0, speed: 5000.0 }),
        ..Conditions::default()
    }
    .sanitized();
    let alts: Vec<f64> = c.wind_levels.iter().map(|l| l.altitude).collect();
    assert_eq!(alts, [1.0, 500.0, 2000.0]);
    assert_eq!((c.wind_levels[0].speed, c.wind_levels[2].speed), (0.0, 12.0), "clamped, and the last of equal altitudes wins");
    assert!(c.wind_levels.iter().all(|l| (0.0..std::f64::consts::TAU).contains(&l.from)));
    assert_eq!(c.location, Some(Location { latitude: 90.0, longitude: -170.0 }));
    assert_eq!(c.air_start, Some(AirStart { altitude: 0.0, speed: 2000.0 }));
    let many: Vec<WindLevel> = (1..50).map(|i| level(f64::from(i) * 100.0, 1.0)).collect();
    assert_eq!(sanitized_levels(&many).len(), MAX_WIND_LEVELS);
}

fn windy() -> FlightDef {
    FlightDef {
        id: 2,
        name: "Windy".to_string(),
        motor: FlightMotor::Motor(MotorRef::new("I284W", "AeroTech")),
        delay: Some(6.0),
        conditions: Conditions { wind_speed: 7.0, turbulence: Turbulence::High, ..Conditions::default() },
        measured_apogee: Some(412.5),
    }
}

fn copy_at_origin() -> SiteCopy {
    SiteCopy { name: "x".to_string(), latitude: 0.0, longitude: 0.0, altitude: 0.0, organiser: None, waiver_ft: None, note: None, origin: SiteOrigin::BuiltIn }
}

#[test]
fn a_site_copy_round_trips_and_an_old_file_has_none() {
    let copy = SiteCopy {
        name: "Test field".to_string(),
        latitude: 34.5,
        longitude: -86.25,
        altitude: 210.0,
        organiser: Some("Club".to_string()),
        waiver_ft: Some(3000.0),
        note: None,
        origin: SiteOrigin::User,
    };
    let mut r = Rocket::default();
    let mut flight = FlightDef::nominal(1);
    flight.conditions.site = Some(copy.clone());
    r.set_flights(vec![flight, FlightDef::nominal(2)]);
    let back = Rocket::from_bytes(&r.to_bytes()).expect("reads back");
    assert_eq!(back.flights()[0].conditions.site, Some(copy));
    assert_eq!(back.flights()[1].conditions.site, None);
    let old: Conditions = serde_json::from_str(r#"{"site_altitude": 50.0}"#).unwrap();
    assert_eq!(old.site, None);
    let bad = Conditions { site: Some(SiteCopy { latitude: f64::NAN, ..copy_at_origin() }), ..Conditions::default() };
    assert_eq!(bad.sanitized().site, None, "a copy that is not a place is dropped");
}

#[test]
fn example_flights_binds_bigger_motor_to_a_real_configuration() {
    let with_bigger = example_flights(Some(2));
    assert_eq!(with_bigger.len(), 4);
    assert_eq!(with_bigger[3].name, "Bigger motor");
    assert_eq!(with_bigger[3].motor, FlightMotor::Config(2));
    let without_bigger = example_flights(None);
    assert_eq!(without_bigger.len(), 3);
    assert!(without_bigger.iter().all(|f| f.motor == FlightMotor::Active));
}

#[test]
fn flights_round_trip_through_the_file() {
    let mut r = Rocket::default();
    let config = r.active_config_id();
    let mut flights = vec![FlightDef::nominal(1), windy()];
    flights.push(FlightDef { id: 3, name: "On config".to_string(), motor: FlightMotor::Config(config), ..FlightDef::nominal(3) });
    r.set_flights(flights.clone());
    let text = crate::format::cbor_text(&r);
    assert!(text.contains("Windy") && text.contains("I284W"));
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.flights(), flights);
    assert_eq!(back, r);
}

#[test]
fn a_document_without_flights_loads_with_nominal() {
    // Files written before flights were stored have no `flights` key (the migration is the serde default).
    let mut value = crate::format::to_value(&Rocket::default());
    value.as_map_mut().unwrap().retain(|(k, _)| k.as_text() != Some("flights"));
    let back = crate::format::from_value(&value).unwrap();
    assert_eq!(back.flights(), [FlightDef::nominal(1)]);
    // An empty list repairs to the same.
    value.as_map_mut().unwrap().push((ciborium::Value::Text("flights".to_string()), ciborium::Value::Array(Vec::new())));
    assert_eq!(crate::format::from_value(&value).unwrap().flights(), [FlightDef::nominal(1)]);
}

#[test]
fn a_flight_of_an_older_file_with_a_drag_source_still_loads() {
    let def: FlightDef = serde_json::from_str(r#"{"id":1,"name":"Old","motor":"Active","drag":"CfdTable"}"#).unwrap();
    assert_eq!(def, FlightDef { name: "Old".to_string(), ..FlightDef::nominal(1) });
    let back: FlightDef = serde_json::from_str(&serde_json::to_string(&windy()).unwrap()).unwrap();
    assert_eq!(back, windy());
}

#[test]
fn loading_repairs_a_bad_flight_list() {
    let mut r = Rocket::default();
    let bad = FlightDef {
        id: 1,
        name: " ".to_string(),
        motor: FlightMotor::Config(4242),
        delay: Some(f64::NAN),
        conditions: Conditions { wind_speed: -3.0, launch_angle: 9.0, temperature: 5.0, wind_from: -std::f64::consts::FRAC_PI_2, ..Conditions::default() },
        measured_apogee: Some(-5.0),
    };
    r.set_flights(vec![FlightDef::nominal(1), bad]);
    let fixed = r.flights();
    assert_eq!(fixed.len(), 2);
    assert_ne!(fixed[0].id, fixed[1].id, "a duplicate id is replaced");
    assert_eq!(fixed[1].name, "Flight 2");
    assert_eq!(fixed[1].motor, FlightMotor::Active, "a configuration that does not exist is dropped");
    assert_eq!(fixed[1].delay, None);
    assert_eq!(fixed[1].measured_apogee, None, "a measurement that cannot be an apogee is dropped");
    let c = &fixed[1].conditions;
    assert_eq!((c.wind_speed, c.launch_angle, c.temperature), (0.0, MAX_LAUNCH_ANGLE, 220.0));
    assert!((c.wind_from - 1.5 * std::f64::consts::PI).abs() < 1e-12);
}

#[test]
fn the_default_plot_layout_is_the_flight_profile_and_is_not_written() {
    let r = Rocket::default();
    let sources: Vec<&str> = r.plot_layout().panels.iter().map(|p| p.sources[0].as_str()).collect();
    assert_eq!(sources, ["altitude", "vertical_velocity", "vertical_acceleration"]);
    assert!(!crate::format::cbor_text(&r).contains("plots"), "the default layout stays out of the file");
    // A file from before the layout existed loads with the default.
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().plot_layout(), &PlotLayout::default());
}

#[test]
fn a_custom_plot_layout_round_trips() {
    let mut r = Rocket::default();
    let mut layout = PlotLayout {
        panels: vec![PlotPanel::new(&["mach"]), PlotPanel::new(&["thrust", "drag", "weight"]), PlotPanel::new(&["cg_station", "cp_station"])],
        x: PlotX::Mach,
        x_key: None,
    };
    layout.panels[1].right = vec!["mass".into()];
    r.set_plot_layout(layout.clone());
    let text = crate::format::cbor_text(&r);
    assert!(text.contains("plots") && text.contains("cp_station"));
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.plot_layout(), &layout);
    assert_eq!(back, r);
    // Any source along x round-trips too.
    layout.x_key = Some("speed".into());
    r.set_plot_layout(layout.clone());
    assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().plot_layout(), &layout);
}

#[test]
fn a_default_layout_writes_neither_the_x_source_nor_a_right_axis() {
    let text = serde_json::to_string(&PlotLayout { x: PlotX::Mach, ..PlotLayout::default() }).unwrap();
    assert!(!text.contains("x_key") && !text.contains("right"), "{text}");
}

#[test]
fn saved_plot_views_round_trip_and_are_repaired() {
    let mut r = Rocket::default();
    assert!(r.plot_views().is_empty());
    assert!(!crate::format::cbor_text(&r).contains("plot_views"));
    let view = |name: &str, x: PlotX| PlotView { name: name.into(), layout: PlotLayout { x, ..PlotLayout::default() } };
    r.set_plot_views(vec![view(" Ascent ", PlotX::Time), view("", PlotX::Time), view("Drift", PlotX::Distance), view("Ascent", PlotX::Mach)]);
    let names: Vec<&str> = r.plot_views().iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["Ascent", "Drift"]);
    assert_eq!(r.plot_views()[0].layout.x, PlotX::Mach);
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.plot_views(), r.plot_views());
    r.set_plot_views((0..40).map(|i| view(&format!("v{i}"), PlotX::Time)).collect());
    assert_eq!(r.plot_views().len(), MAX_PLOT_VIEWS);
}

#[test]
fn plot_layouts_are_repaired() {
    let mut r = Rocket::default();
    // Repeats, empty panels and too many sources or panels are cleaned; nothing left means the default.
    r.set_plot_layout(PlotLayout {
        panels: vec![PlotPanel::new(&["a", "a", "b", "c", "d", "e"]), PlotPanel::new::<&str>(&[]), PlotPanel::new(&["f"])],
        x: PlotX::Time,
        x_key: None,
    });
    let panels = &r.plot_layout().panels;
    assert_eq!(panels.len(), 2);
    assert_eq!(panels[0].sources, ["a", "b", "c", "d"]);
    r.set_plot_layout(PlotLayout { panels: (0..20).map(|i| PlotPanel::new(&[format!("s{i}")])).collect(), ..PlotLayout::default() });
    assert_eq!(r.plot_layout().panels.len(), MAX_PLOT_PANELS);
    r.set_plot_layout(PlotLayout { panels: Vec::new(), ..PlotLayout::default() });
    assert_eq!(r.plot_layout(), &PlotLayout::default());
    // The same repair runs on load.
    let mut value = crate::format::to_value(&Rocket::default());
    use ciborium::cbor;
    let panels = cbor!({ "panels" => [{ "sources" => [] }] }).unwrap();
    value.as_map_mut().unwrap().push((ciborium::Value::Text("plots".to_string()), panels));
    assert_eq!(crate::format::from_value(&value).unwrap().plot_layout(), &PlotLayout::default());
}

fn forecast_source() -> ValueSource {
    ValueSource {
        kind: SourceKind::Forecast,
        service: "Open-Meteo".to_string(),
        valid: "2026-12-10T14:00:00-08:00".to_string(),
        fetched: "2026-12-10T17:12:03Z".to_string(),
        station: String::new(),
        grid: Some(Location { latitude: 35.352352, longitude: -117.818504 }),
    }
}

#[test]
fn where_the_conditions_came_from_round_trips() {
    let mut flight = FlightDef::nominal(1);
    flight.conditions.provenance =
        Provenance { site: Some(ValueSource::typed()), wind: Some(forecast_source()), temperature: Some(ValueSource::imported("OpenRocket")) };
    let mut r = Rocket::default();
    r.set_flights(vec![flight.clone(), FlightDef::nominal(2)]);
    let back = Rocket::from_bytes(&r.to_bytes()).expect("reads back");
    assert_eq!(back.flights()[0].conditions.provenance, flight.conditions.provenance);
    assert!(back.flights()[1].conditions.provenance.is_empty());
    assert_eq!(back, r);
}

#[test]
fn a_flight_without_provenance_writes_none_and_an_older_file_reads() {
    let r = Rocket::default();
    assert!(!crate::format::cbor_text(&r).contains("provenance"), "nothing recorded, nothing written");
    let old: Conditions = serde_json::from_str(r#"{"site_altitude": 50.0}"#).unwrap();
    assert!(old.provenance.is_empty());
    let text = serde_json::to_string(&ValueSource::typed()).unwrap();
    assert_eq!(text, r#"{"kind":"Typed"}"#, "empty strings and no grid point stay out of the file");
}

/// Provenance is a field older readers can skip, so a document that has it still requires the base format (see the format docs).
#[test]
fn provenance_does_not_raise_the_required_format() {
    let mut flight = FlightDef::nominal(1);
    flight.conditions.provenance.wind = Some(forecast_source());
    let mut r = Rocket::default();
    r.set_flights(vec![flight]);
    assert_eq!(r.requires(), crate::FORMAT_BASE);
    let bytes = r.to_bytes();
    assert_eq!((u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]])), (1, 0));
    assert!(crate::format::cbor_text(&r).contains("provenance"));
}

#[test]
fn a_grid_point_that_is_not_a_place_is_dropped() {
    let bad = ValueSource { grid: Some(Location { latitude: f64::NAN, longitude: 0.0 }), ..forecast_source() };
    let c = Conditions { provenance: Provenance { wind: Some(bad), ..Provenance::default() }, ..Conditions::default() }.sanitized();
    assert_eq!(c.provenance.wind.map(|s| s.grid), Some(None));
}

#[test]
fn a_measured_apogee_round_trips_and_is_not_written_when_absent() {
    let back: FlightDef = serde_json::from_str(&serde_json::to_string(&windy()).unwrap()).unwrap();
    assert_eq!(back.measured_apogee, Some(412.5));
    assert!(!serde_json::to_string(&FlightDef::nominal(1)).unwrap().contains("measured_apogee"));
    let mut r = Rocket::default();
    r.set_flights(vec![
        FlightDef { measured_apogee: Some(f64::NAN), ..FlightDef::nominal(1) },
        FlightDef { measured_apogee: Some(300.0), ..FlightDef::nominal(2) },
    ]);
    let bytes = r.to_bytes();
    let loaded = Rocket::from_bytes(&bytes).unwrap();
    assert_eq!(loaded.flights().iter().map(|f| f.measured_apogee).collect::<Vec<_>>(), [None, Some(300.0)]);
}
