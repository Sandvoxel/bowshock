//! The parts bin's tiles: `builder/items.toml` in the `bowshock-data` submodule, compiled in and read once on first use.
//!
//! The file lists every tile by category (`[[airframe]]`, `[[fins]]`, `[[internal]]`, `[[recovery]]`, `[[mass]]`), in the bin's
//! order. A tile has a `name`, optional search `aliases`, and the default part it adds as `axial`, `radial` or `internal` in the
//! model's serde form (the form presets use). [`items`](super::items) turns them into the bin's rows.

use std::collections::HashSet;
use std::sync::LazyLock;

use bowshock_model::{InternalKind, PartKind, RadialKind};
use serde::Deserialize;

/// The file as compiled in.
const SOURCE: &str = include_str!("../../../../../data/builder/items.toml");

/// What a tile adds, by what kind of part it is.
#[derive(Debug, Clone)]
pub enum Adds {
    /// A nose cone, tube or transition.
    Axial(PartKind),
    /// Fins, a lug, a rail button or a pod.
    Radial(RadialKind),
    /// Something that lives inside an axial part.
    Internal(InternalKind),
}

/// One tile of the bin.
#[derive(Debug, Clone)]
pub struct Tile {
    /// The tile's label; the bin's code knows a few by it (see `items::BAY_NAME` and its neighbours).
    pub name: String,
    /// Search words the tile is also found by, lower case.
    pub aliases: Vec<String>,
    /// The default part a click adds.
    pub adds: Adds,
}

/// The tiles of every category, in order.
#[derive(Debug, Clone)]
pub struct Tiles {
    /// The airframe: axial parts, the tube coupler (internal) and the pod (radial), in the bin's order.
    pub airframe: Vec<Tile>,
    /// Fins and guides (radial).
    pub fins: Vec<Tile>,
    /// Structure (internal).
    pub internal: Vec<Tile>,
    /// Recovery devices (internal).
    pub recovery: Vec<Tile>,
    /// Mass components (internal).
    pub mass: Vec<Tile>,
}

/// A tile as the file spells it: exactly one of `axial`, `radial` and `internal`.
#[derive(Deserialize)]
struct RawTile {
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    axial: Option<PartKind>,
    radial: Option<RadialKind>,
    internal: Option<InternalKind>,
}

#[derive(Deserialize)]
struct RawFile {
    airframe: Vec<RawTile>,
    fins: Vec<RawTile>,
    internal: Vec<RawTile>,
    recovery: Vec<RawTile>,
    mass: Vec<RawTile>,
}

/// The kinds of part a category may list.
#[derive(Clone, Copy)]
struct Allowed {
    axial: bool,
    radial: bool,
    internal: bool,
}

const ANY: Allowed = Allowed { axial: true, radial: true, internal: true };
const RADIAL: Allowed = Allowed { axial: false, radial: true, internal: false };
const INTERNAL: Allowed = Allowed { axial: false, radial: false, internal: true };

fn tiles(category: &str, allowed: Allowed, raw: Vec<RawTile>) -> Result<Vec<Tile>, String> {
    raw.into_iter()
        .map(|t| {
            let what = format!("[[{category}]] `{}`", t.name);
            let adds = match (t.axial, t.radial, t.internal) {
                (Some(k), None, None) if allowed.axial => Adds::Axial(k),
                (None, Some(k), None) if allowed.radial => Adds::Radial(k),
                (None, None, Some(k)) if allowed.internal => Adds::Internal(k),
                _ => return Err(format!("{what} must have one default part of a kind this category lists")),
            };
            if t.name.trim().is_empty() {
                return Err(format!("[[{category}]] has a tile with no name"));
            }
            Ok(Tile { name: t.name, aliases: t.aliases.into_iter().map(|a| a.to_lowercase()).collect(), adds })
        })
        .collect()
}

/// Parses the text of an items file. Tile names are unique across the bin.
pub fn parse(text: &str) -> Result<Tiles, String> {
    let file: RawFile = toml::from_str(text).map_err(|e| e.to_string())?;
    let all = Tiles {
        airframe: tiles("airframe", ANY, file.airframe)?,
        fins: tiles("fins", RADIAL, file.fins)?,
        internal: tiles("internal", INTERNAL, file.internal)?,
        recovery: tiles("recovery", INTERNAL, file.recovery)?,
        mass: tiles("mass", INTERNAL, file.mass)?,
    };
    let mut names = HashSet::new();
    for tile in all.every() {
        if !names.insert(tile.name.as_str()) {
            return Err(format!("the tile name `{}` is used twice", tile.name));
        }
    }
    Ok(all)
}

impl Tiles {
    /// Every tile of every category.
    pub fn every(&self) -> impl Iterator<Item = &Tile> {
        [&self.airframe, &self.fins, &self.internal, &self.recovery, &self.mass].into_iter().flatten()
    }
}

/// The bin's tiles, parsed from the compiled-in file on first use.
///
/// # Panics
/// Never in practice: the file is checked by this module's tests.
pub fn bundled() -> &'static Tiles {
    static TILES: LazyLock<Tiles> = LazyLock::new(|| parse(SOURCE).unwrap_or_else(|e| panic!("builder/items.toml is invalid: {e}")));
    &TILES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::parts_bin::items::{BAY_BAND, BAY_NAME, BULKHEAD_NAME, COUPLER_NAME, POD_NAME};

    fn find(name: &str) -> &'static Tile {
        bundled().every().find(|t| t.name == name).unwrap_or_else(|| panic!("no tile named {name}"))
    }

    #[test]
    fn the_bundled_file_parses_with_every_category_filled() {
        let tiles = bundled();
        for (name, list) in
            [("airframe", &tiles.airframe), ("fins", &tiles.fins), ("internal", &tiles.internal), ("recovery", &tiles.recovery), ("mass", &tiles.mass)]
        {
            assert!(!list.is_empty(), "no {name} tiles");
        }
    }

    #[test]
    fn the_tiles_the_code_places_itself_are_there_by_name() {
        assert!(
            matches!(find(BAY_NAME).adds, Adds::Axial(PartKind::BodyTube { length, .. }) if (length - BAY_BAND).abs() < 1e-12),
            "the bay tile is one switch band long"
        );
        assert!(matches!(find(BULKHEAD_NAME).adds, Adds::Internal(InternalKind::Bulkhead(_))));
        assert!(matches!(find(COUPLER_NAME).adds, Adds::Internal(InternalKind::Coupler { .. })));
        assert!(matches!(&find(POD_NAME).adds, Adds::Radial(k) if k.is_pod()));
    }

    #[test]
    fn a_tile_has_one_default_of_a_kind_its_category_lists() {
        let axial = "[[airframe]]\nname = \"A\"\naxial = { BodyTube = { length = 1.0, diameter = 0.1 } }\n";
        let rest = "fins = []\ninternal = []\nrecovery = []\nmass = []\n";
        assert_eq!(parse(&format!("{rest}\n{axial}")).unwrap().airframe.len(), 1);
        let two = "[[airframe]]\nname = \"A\"\naxial = { BodyTube = { length = 1.0, diameter = 0.1 } }\nradial = { LaunchLug = { length = 0.05, diameter = 0.01 } }\n";
        assert!(parse(&format!("{rest}\n{two}")).unwrap_err().contains("one default part"));
        let wrong = "[[fins]]\nname = \"A\"\naxial = { BodyTube = { length = 1.0, diameter = 0.1 } }\n";
        assert!(parse(&format!("airframe = []\ninternal = []\nrecovery = []\nmass = []\n{wrong}")).unwrap_err().contains("[[fins]]"));
        let twice = format!("{axial}\n{axial}");
        assert!(parse(&format!("{rest}\n{twice}")).unwrap_err().contains("used twice"));
    }
}
