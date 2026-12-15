//! The example rockets that ship with the app: File > EXAMPLES lists them, File > Open example opens [`DEFAULT`] (or `BOWSHOCK_EXAMPLE=<id>`).
//! Regenerate with `BOWSHOCK_WRITE_EXAMPLE=1 cargo test -p bowshock --bin bowshock example`.

/// One example rocket.
#[derive(Debug)]
pub struct Example {
    /// Its file name without the extension, and the value `BOWSHOCK_EXAMPLE` takes.
    pub id: &'static str,
    /// What the menu calls it.
    pub name: &'static str,
    /// Its motor, short (the menu's hint column).
    pub blurb: &'static str,
    /// The `.bowshock` file.
    pub bytes: &'static [u8],
}

/// The example `⌘E` opens.
pub const DEFAULT: &str = "hpr_l1_cert";

/// Every example, in the order the menu lists them (smallest first).
pub const ALL: &[Example] = &[
    Example { id: "lark_lpr", name: "Lark (low power)", blurb: "C6-5", bytes: include_bytes!("../../bowshock/assets/examples/lark_lpr.bowshock") },
    Example {
        id: "hpr_l1_cert",
        name: "L1 certification rocket",
        blurb: "H128W",
        bytes: include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock"),
    },
    Example {
        id: "cluster_three", name: "Cluster of three", blurb: "3× H70W", bytes: include_bytes!("../../bowshock/assets/examples/cluster_three.bowshock")
    },
    Example { id: "two_stage", name: "Two-stage", blurb: "I284W + H128W", bytes: include_bytes!("../../bowshock/assets/examples/two_stage.bowshock") },
    Example { id: "dual_deploy_l2", name: "Dual-deploy L2", blurb: "J415W", bytes: include_bytes!("../../bowshock/assets/examples/dual_deploy_l2.bowshock") },
    Example { id: "l3_cert", name: "L3 certification rocket", blurb: "M1297W", bytes: include_bytes!("../../bowshock/assets/examples/l3_cert.bowshock") },
    Example {
        id: "sounding_rocket",
        name: "Sounding rocket",
        blurb: "L1150R",
        bytes: include_bytes!("../../bowshock/assets/examples/sounding_rocket.bowshock"),
    },
    Example {
        id: "min_diameter_mach2",
        name: "Minimum diameter, Mach 2",
        blurb: "K1440",
        bytes: include_bytes!("../../bowshock/assets/examples/min_diameter_mach2.bowshock"),
    },
];

/// The example with this id.
pub fn get(id: &str) -> Option<&'static Example> {
    ALL.iter().find(|e| e.id == id)
}

/// The example `id` as a rocket; panics on an unknown id or a file that does not load (the examples are tested to).
pub fn load(id: &str) -> bowshock_model::Rocket {
    bowshock_model::Rocket::from_bytes(get(id).expect("a known example").bytes).expect("the example loads")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_loads_and_the_default_is_listed() {
        assert!(get(DEFAULT).is_some());
        for e in ALL {
            let rocket = bowshock_model::Rocket::from_bytes(e.bytes).unwrap_or_else(|err| panic!("{}: {err}", e.id));
            assert!(!rocket.parts().is_empty(), "{} has parts", e.id);
        }
        let mut ids: Vec<&str> = ALL.iter().map(|e| e.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len(), "ids are unique");
    }

    #[test]
    fn no_example_has_a_motor_running_into_a_solid_part() {
        use bowshock_sim::from_model::{warnings_with, Balance, Check, Limits};
        let db = bowshock_motors::MotorDb::bundled();
        let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
        for e in ALL {
            let rocket = bowshock_model::Rocket::from_bytes(e.bytes).unwrap();
            let clashes: Vec<String> = warnings_with(&rocket, &db, &balance, &Limits::default())
                .into_iter()
                .filter(|w| w.check == Some(Check::MotorClash))
                .map(|w| w.message)
                .collect();
            assert!(clashes.is_empty(), "{}: {clashes:?}", e.id);
        }
    }
}
