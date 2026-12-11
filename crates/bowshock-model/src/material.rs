//! Materials and surface finishes.
//!
//! The densities are typical handbook values for the common model-rocketry materials: bulk materials in kg/m^3, surface
//! materials (fabric, film) in kg/m^2 and lines (cord, shroud line) in kg/m. Finish roughness heights are rows of Hoerner's table of
//! approximate surface roughness heights (*Fluid-Dynamic Drag*, p. 5-3; Barrowman 1967 table 4-1; Niskanen 2009 table 3.2), see [`Finish`].
//!
//! Each bulk material also carries the shear modulus the fin flutter estimate uses ([`Material::shear_modulus`]) and where
//! that number comes from ([`Material::shear_source`]): G10 fiberglass is Bennett's 600 ksi (*Fin Flutter Analysis Revisited
//! (Again)*, 2023); woods follow the USDA *Wood Handbook* (FPL-GTR-190, ch. 5), whose shear moduli run about a sixteenth of
//! the modulus along the grain (cross-plied plywood shears in-plane as its plies do); metals are handbook values; plastics are
//! `E / 2(1 + ν)` from typical data-sheet moduli with `ν ≈ 0.35`; the paper and fibre tubes are estimates. A real laminate's
//! stiffness depends on its layup, so a measured value belongs in the fin's own override.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::RwLock;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How a [`Material`]'s density is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaterialKind {
    /// Solid stock: density in kg/m^3 (tubes, plates, nose cones).
    Bulk,
    /// Sheet stock: density in kg/m^2 (parachute and streamer fabric).
    Surface,
    /// Cord: density in kg/m (shroud lines, shock cord).
    Line,
}

impl MaterialKind {
    /// Unit label of the density: `kg/m³`, `kg/m²` or `kg/m`.
    pub fn density_unit(self) -> &'static str {
        match self {
            MaterialKind::Bulk => "kg/m³",
            MaterialKind::Surface => "kg/m²",
            MaterialKind::Line => "kg/m",
        }
    }
}

/// Stable key of a [`Material`] in the built-in database. Serialised as its key string (`"cardboard"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaterialId(&'static str);

macro_rules! material_ids {
    ($($const_name:ident = $key:literal),* $(,)?) => {
        impl MaterialId {
            $(
                #[doc = concat!("The `", $key, "` material.")]
                pub const $const_name: MaterialId = MaterialId($key);
            )*
        }
    };
}

material_ids! {
    CARDBOARD = "cardboard",
    KRAFT_PHENOLIC = "kraft_phenolic",
    BLUE_TUBE = "blue_tube",
    FIBERGLASS = "fiberglass",
    CARBON_FIBER = "carbon_fiber",
    BASSWOOD = "basswood",
    BALSA = "balsa",
    BIRCH_PLYWOOD = "birch_plywood",
    AIRCRAFT_PLYWOOD = "aircraft_plywood",
    ALUMINUM = "aluminum",
    STEEL = "steel",
    BRASS = "brass",
    LEAD = "lead",
    PLA = "pla",
    ABS = "abs",
    POLYCARBONATE = "polycarbonate",
    POLYSTYRENE = "polystyrene",
    EPOXY = "epoxy",
    RIPSTOP_NYLON = "ripstop_nylon",
    MYLAR = "mylar",
    KEVLAR_LINE = "kevlar_line",
    BRAIDED_NYLON_2MM = "braided_nylon_2mm",
    BRAIDED_NYLON_3MM = "braided_nylon_3mm",
    TUBULAR_NYLON_11MM = "tubular_nylon_11mm",
    ELASTIC_CORD_2MM = "elastic_cord_2mm",
    ELASTIC_CORD_6MM = "elastic_cord_6mm",
}

/// One entry of the material database.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Material {
    /// Database key.
    pub id: MaterialId,
    /// Display name.
    pub name: &'static str,
    /// Density: kg/m^3 for [`MaterialKind::Bulk`], kg/m^2 for [`MaterialKind::Surface`], kg/m for [`MaterialKind::Line`].
    pub density: f64,
    /// What the density is per.
    pub kind: MaterialKind,
    /// A typical shell wall thickness for this stock, metres: what a new tube, nose or transition made of it gets. Zero for
    /// surface and line materials.
    pub default_wall: f64,
    /// Shear modulus `G` of the stock, Pa: what the fin flutter estimate uses unless a fin overrides it. Zero for surface and
    /// line materials.
    pub shear_modulus: f64,
    /// Where [`Material::shear_modulus`] comes from, in a few words (`"Bennett 2023 · G10, 600 ksi"`); empty for surface and
    /// line materials.
    pub shear_source: &'static str,
}

const fn bulk(id: MaterialId, name: &'static str, density: f64, default_wall: f64, shear: (f64, &'static str)) -> Material {
    Material { id, name, density, kind: MaterialKind::Bulk, default_wall, shear_modulus: shear.0, shear_source: shear.1 }
}

const fn surface(id: MaterialId, name: &'static str, density: f64) -> Material {
    Material { id, name, density, kind: MaterialKind::Surface, default_wall: 0.0, shear_modulus: 0.0, shear_source: "" }
}

const fn line(id: MaterialId, name: &'static str, density: f64) -> Material {
    Material { id, name, density, kind: MaterialKind::Line, default_wall: 0.0, shear_modulus: 0.0, shear_source: "" }
}

// The shear moduli of the bulk materials with their sources (see the module docs).
const WOOD: &str = "USDA Wood Handbook · G ≈ E∥/16";
const PLASTIC: &str = "E/2(1+ν) from data-sheet E";
const G_CARDBOARD: (f64, &str) = (0.3e9, "Estimate · paperboard");
const G_KRAFT_PHENOLIC: (f64, &str) = (1.5e9, "Estimate · paper phenolic");
const G_BLUE_TUBE: (f64, &str) = (2.0e9, "Estimate · vulcanised fibre");
const G_FIBERGLASS: (f64, &str) = (4.14e9, "Bennett 2023 · G10, 600 ksi");
const G_CARBON_FIBER: (f64, &str) = (5.0e9, "Supplier data · woven 0/90 in-plane");
const G_BASSWOOD: (f64, &str) = (0.6e9, WOOD);
const G_BALSA: (f64, &str) = (0.2e9, WOOD);
const G_BIRCH_PLYWOOD: (f64, &str) = (0.85e9, WOOD);
const G_ALUMINUM: (f64, &str) = (26.0e9, "Handbook · 6061-T6");
const G_STEEL: (f64, &str) = (79.0e9, "Handbook · carbon steel");
const G_BRASS: (f64, &str) = (39.0e9, "Handbook · cartridge brass");
const G_LEAD: (f64, &str) = (5.6e9, "Handbook · lead");
const G_PLA: (f64, &str) = (1.2e9, PLASTIC);
const G_ABS: (f64, &str) = (0.8e9, PLASTIC);
const G_POLYCARBONATE: (f64, &str) = (0.85e9, PLASTIC);
const G_POLYSTYRENE: (f64, &str) = (1.2e9, PLASTIC);
const G_EPOXY: (f64, &str) = (1.1e9, PLASTIC);

/// The built-in database, bulk materials first, then surface, then line.
///
/// Never change a built-in material's properties once released: saved files rely on them. Add a new key instead.
static MATERIALS: [Material; 26] = [
    bulk(MaterialId::CARDBOARD, "Cardboard", 680.0, 0.0016, G_CARDBOARD),
    bulk(MaterialId::KRAFT_PHENOLIC, "Kraft phenolic", 950.0, 0.0016, G_KRAFT_PHENOLIC),
    bulk(MaterialId::BLUE_TUBE, "Blue tube", 1300.0, 0.0016, G_BLUE_TUBE),
    bulk(MaterialId::FIBERGLASS, "Fiberglass", 1850.0, 0.0015, G_FIBERGLASS),
    bulk(MaterialId::CARBON_FIBER, "Carbon fiber", 1780.0, 0.0012, G_CARBON_FIBER),
    bulk(MaterialId::BASSWOOD, "Basswood", 500.0, 0.003, G_BASSWOOD),
    bulk(MaterialId::BALSA, "Balsa", 170.0, 0.003, G_BALSA),
    bulk(MaterialId::BIRCH_PLYWOOD, "Birch plywood", 630.0, 0.003, G_BIRCH_PLYWOOD),
    bulk(MaterialId::AIRCRAFT_PLYWOOD, "Aircraft plywood", 630.0, 0.003, G_BIRCH_PLYWOOD),
    bulk(MaterialId::ALUMINUM, "Aluminum", 2700.0, 0.0015, G_ALUMINUM),
    bulk(MaterialId::STEEL, "Steel", 7850.0, 0.001, G_STEEL),
    bulk(MaterialId::BRASS, "Brass", 8500.0, 0.001, G_BRASS),
    bulk(MaterialId::LEAD, "Lead", 11340.0, 0.002, G_LEAD),
    bulk(MaterialId::PLA, "PLA", 1250.0, 0.002, G_PLA),
    bulk(MaterialId::ABS, "ABS", 1050.0, 0.002, G_ABS),
    bulk(MaterialId::POLYCARBONATE, "Polycarbonate", 1200.0, 0.002, G_POLYCARBONATE),
    bulk(MaterialId::POLYSTYRENE, "Polystyrene", 1050.0, 0.002, G_POLYSTYRENE),
    bulk(MaterialId::EPOXY, "Epoxy", 1100.0, 0.002, G_EPOXY),
    surface(MaterialId::RIPSTOP_NYLON, "Ripstop nylon", 0.067),
    surface(MaterialId::MYLAR, "Mylar", 0.021),
    line(MaterialId::KEVLAR_LINE, "Kevlar line (1/8 in)", 0.0035),
    line(MaterialId::BRAIDED_NYLON_2MM, "Braided nylon (2 mm, 1/16 in)", 0.001),
    line(MaterialId::BRAIDED_NYLON_3MM, "Braided nylon (3 mm, 1/8 in)", 0.0035),
    line(MaterialId::TUBULAR_NYLON_11MM, "Tubular nylon (11 mm, 7/16 in)", 0.013),
    line(MaterialId::ELASTIC_CORD_2MM, "Nylon elastic cord (2 mm, 1/16 in)", 0.0018),
    line(MaterialId::ELASTIC_CORD_6MM, "Nylon elastic cord (flat 6 mm, 1/4 in)", 0.0045),
];

/// Every material in the built-in database (what the pickers offer; materials carried in by opened files are not listed).
pub fn materials() -> &'static [Material] {
    &MATERIALS
}

/// The built-in materials measured the same way as `kind` (for a material select that only offers what fits).
pub fn materials_of_kind(kind: MaterialKind) -> impl Iterator<Item = &'static Material> {
    MATERIALS.iter().filter(move |m| m.kind == kind)
}

/// A material as a file carries it (see [`crate::format`]): every property, so a reader that does not know the key still has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialCopy {
    /// Database key.
    pub key: String,
    /// Display name.
    pub name: String,
    /// Density in the unit of `kind`.
    pub density: f64,
    /// What the density is per.
    pub kind: MaterialKind,
    /// Typical wall, m.
    pub default_wall: f64,
    /// Shear modulus, Pa.
    pub shear_modulus: f64,
    /// Where the shear modulus comes from.
    pub shear_source: String,
}

impl From<&Material> for MaterialCopy {
    fn from(m: &Material) -> MaterialCopy {
        MaterialCopy {
            key: m.id.0.to_string(),
            name: m.name.to_string(),
            density: m.density,
            kind: m.kind,
            default_wall: m.default_wall,
            shear_modulus: m.shear_modulus,
            shear_source: m.shear_source.to_string(),
        }
    }
}

/// Materials files brought in that the built-in table does not know (see [`register_carried`]). Entries are leaked: there are
/// only ever a handful, and a [`MaterialId`] is a `&'static str`.
static CARRIED: RwLock<Vec<&'static Material>> = RwLock::new(Vec::new());

thread_local! {
    /// The keys serialised while [`collect_used`] runs.
    static USED: RefCell<Option<BTreeSet<&'static str>>> = const { RefCell::new(None) };
}

/// Runs `f` (which serialises a document) and returns its result with a copy of every material the serialisation wrote.
pub(crate) fn collect_used<T>(f: impl FnOnce() -> T) -> (T, Vec<MaterialCopy>) {
    let outer = USED.with(|u| u.borrow_mut().replace(BTreeSet::new()));
    let out = f();
    let used = USED.with(|u| std::mem::replace(&mut *u.borrow_mut(), outer)).unwrap_or_default();
    (out, used.into_iter().map(|key| MaterialCopy::from(MaterialId(key).material())).collect())
}

/// Copies of the materials files brought into this process that the built-in table lacks (for a local file, such as a crash
/// recovery file, that must read back in another process).
pub fn carried_materials() -> Vec<MaterialCopy> {
    CARRIED.read().unwrap_or_else(|e| e.into_inner()).iter().map(|m| MaterialCopy::from(*m)).collect()
}

/// Makes each material of `copies` available under its key, unless this build already knows the key (its own table wins).
pub fn register_materials(copies: &[MaterialCopy]) {
    copies.iter().for_each(register_carried);
}

/// Makes a material a file carried available under its key, unless this build already knows the key (its own table wins).
pub(crate) fn register_carried(c: &MaterialCopy) {
    if MaterialId::from_key(&c.key).is_some() {
        return;
    }
    let mut carried = CARRIED.write().unwrap_or_else(|e| e.into_inner());
    // Another thread may have registered it since the check above.
    if carried.iter().any(|m| m.id.0 == c.key) {
        return;
    }
    let key: &'static str = Box::leak(c.key.clone().into_boxed_str());
    let material = Material {
        id: MaterialId(key),
        name: Box::leak(c.name.clone().into_boxed_str()),
        density: c.density,
        kind: c.kind,
        default_wall: c.default_wall,
        shear_modulus: c.shear_modulus,
        shear_source: Box::leak(c.shear_source.clone().into_boxed_str()),
    };
    carried.push(Box::leak(Box::new(material)));
}

fn carried(key: &str) -> Option<&'static Material> {
    CARRIED.read().unwrap_or_else(|e| e.into_inner()).iter().copied().find(|m| m.id.0 == key)
}

impl MaterialId {
    /// The database key, e.g. `"cardboard"`.
    pub fn key(self) -> &'static str {
        self.0
    }

    /// The material with database key `key`: a built-in one, else one an opened file carried.
    pub fn from_key(key: &str) -> Option<MaterialId> {
        MATERIALS.iter().find(|m| m.id.0 == key).map(|m| m.id).or_else(|| carried(key).map(|m| m.id))
    }

    /// The database entry.
    pub fn material(self) -> &'static Material {
        // Ids are only made from the table's own keys or carried ones, so the lookup cannot miss.
        MATERIALS.iter().find(|m| m.id == self).or_else(|| carried(self.0)).unwrap_or(&MATERIALS[0])
    }

    /// Display name.
    pub fn name(self) -> &'static str {
        self.material().name
    }

    /// Density in the unit of [`Material::kind`].
    pub fn density(self) -> f64 {
        self.material().density
    }

    /// Shear modulus in Pa (see [`Material::shear_modulus`]); 0 for surface and line stock.
    pub fn shear_modulus(self) -> f64 {
        self.material().shear_modulus
    }

    /// Whether this is bulk, surface or line stock.
    pub fn kind(self) -> MaterialKind {
        self.material().kind
    }

    /// The density if the material is `kind`, else that of `fallback` (a part given the wrong sort of stock still has a mass).
    pub(crate) fn density_as(self, kind: MaterialKind, fallback: MaterialId) -> f64 {
        let m = self.material();
        if m.kind == kind {
            m.density
        } else {
            fallback.material().density
        }
    }
}

impl Serialize for MaterialId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        USED.with(|u| {
            if let Some(used) = u.borrow_mut().as_mut() {
                used.insert(self.0);
            }
        });
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for MaterialId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let key = String::deserialize(d)?;
        MaterialId::from_key(&key).ok_or_else(|| D::Error::custom(format!("unknown material `{key}`")))
    }
}

/// Surface finish of a part's outside, which sets its skin-friction roughness (the equivalent sand-grain height of Hoerner's table of approximate surface roughness
/// heights, *Fluid-Dynamic Drag* (1965) p. 5-3, reproduced as table 4-1 of Barrowman's 1967 thesis and table 3.2 of Niskanen 2009).
///
/// Each finish takes the published row that describes it. Hoerner's rows, in µm: mirror 0, average glass 0.1, finished and polished 0.5, aircraft sheet metal 2,
/// optimum paint-sprayed 5, planed wooden boards 15, paint in aircraft mass production 20, bare steel plating 50, smooth cement 50, asphalt coating 100,
/// dip-galvanized 150, incorrectly sprayed aircraft paint 200, cast iron 250, raw wooden boards 500, concrete 1000. Missile DATCOM's table of the same kind lists
/// smooth matte paint carefully applied 6.4 µm, standard camouflage paint 10.2 µm and mass-production camouflage spray 30.5 µm, which brackets the 20 µm of ordinary paint.
/// Until the 2026-12 revision the default was 60 µm (the "regular paint" value of `.ork` files), a value that is in none of those tables; the old 20 µm "smooth paint", 2 µm "polished" and
/// 60 µm "regular paint" are now 5, 0.5 and 20 µm. No table has a row for an unsanded body tube: "unfinished" is an own estimate at the nearest row of a coarse surface.
///
/// [`Finish::Custom`] holds any other roughness, in whole nanometres so the type stays `Eq + Hash`: the 60 µm "regular paint" of `.ork` files (the `.ork` importer keeps
/// the file's values exactly, see [`Finish::from_roughness`]), a measured surface, a coating a table does not list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum Finish {
    /// 500 µm: raw wooden boards.
    Rough,
    /// 150 µm: dip-galvanized metal, the nearest published row for an unsanded, textured tube (own estimate).
    Unfinished,
    /// 20 µm: paint in aircraft mass production, the published row of ordinary paint (the default).
    #[default]
    RegularPaint,
    /// 5 µm: optimum paint-sprayed surface.
    SmoothPaint,
    /// 0.5 µm: finished and polished surface.
    Polished,
    /// The user's own roughness, in nanometres (at most [`Finish::MAX_CUSTOM_NM`]). Added in file format 1.1: a document that uses it
    /// needs a 1.1 reader ([`Rocket::requires`](crate::Rocket::requires)).
    Custom(u32),
}

// By hand, not derived: the file format needs to know whether a document uses `Custom` ([`sees_custom_finish`]). The encoding is the derived one.
impl Serialize for Finish {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        const NAME: &str = "Finish";
        match self {
            Finish::Rough => s.serialize_unit_variant(NAME, 0, "Rough"),
            Finish::Unfinished => s.serialize_unit_variant(NAME, 1, "Unfinished"),
            Finish::RegularPaint => s.serialize_unit_variant(NAME, 2, "RegularPaint"),
            Finish::SmoothPaint => s.serialize_unit_variant(NAME, 3, "SmoothPaint"),
            Finish::Polished => s.serialize_unit_variant(NAME, 4, "Polished"),
            Finish::Custom(nm) => {
                CUSTOM_FINISH_SEEN.with(|seen| seen.set(true));
                s.serialize_newtype_variant(NAME, 5, "Custom", nm)
            }
        }
    }
}

thread_local! {
    /// Whether a `Finish::Custom` was serialised since [`sees_custom_finish`] started.
    static CUSTOM_FINISH_SEEN: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` (which serialises a document) and tells whether it wrote a [`Finish::Custom`].
pub(crate) fn sees_custom_finish<T>(f: impl FnOnce() -> T) -> (T, bool) {
    let outer = CUSTOM_FINISH_SEEN.with(|seen| seen.replace(false));
    let out = f();
    (out, CUSTOM_FINISH_SEEN.with(|seen| seen.replace(outer)))
}

impl Finish {
    /// Every preset finish, roughest first ([`Custom`](Finish::Custom) is not one).
    pub const ALL: [Finish; 5] = [Finish::Rough, Finish::Unfinished, Finish::RegularPaint, Finish::SmoothPaint, Finish::Polished];

    /// The largest custom roughness, in nanometres (10 mm: past that a surface is geometry, not roughness).
    pub const MAX_CUSTOM_NM: u32 = 10_000_000;

    /// A custom finish of `metres` (rounded to a nanometre, kept in `0 ..= 10 mm`; not finite counts as 0). Always [`Custom`](Finish::Custom), even
    /// where a preset has the same roughness: this is what a field the user is typing into makes.
    pub fn custom(metres: f64) -> Finish {
        let nm = if metres.is_finite() { (metres * 1e9).round().clamp(0.0, f64::from(Finish::MAX_CUSTOM_NM)) } else { 0.0 };
        Finish::Custom(nm as u32)
    }

    /// The finish of a roughness read from elsewhere (an OpenRocket file): the preset that has exactly this roughness (to a nanometre), else a
    /// [`Custom`](Finish::Custom) one.
    pub fn from_roughness(metres: f64) -> Finish {
        let custom = Finish::custom(metres);
        Finish::ALL.into_iter().find(|f| (f.roughness() - custom.roughness()).abs() < 0.5e-9).unwrap_or(custom)
    }

    /// Equivalent sand-grain roughness height in metres.
    pub fn roughness(self) -> f64 {
        match self {
            Finish::Rough => 500e-6,
            Finish::Unfinished => 150e-6,
            Finish::RegularPaint => 20e-6,
            Finish::SmoothPaint => 5e-6,
            Finish::Polished => 0.5e-6,
            Finish::Custom(nm) => f64::from(nm.min(Finish::MAX_CUSTOM_NM)) / 1e9,
        }
    }

    /// Display name (`Custom` for any custom roughness; [`label`](Self::label) has its value).
    pub fn name(self) -> &'static str {
        match self {
            Finish::Rough => "Rough",
            Finish::Unfinished => "Unfinished",
            Finish::RegularPaint => "Regular paint",
            Finish::SmoothPaint => "Smooth paint",
            Finish::Polished => "Polished",
            Finish::Custom(_) => "Custom",
        }
    }

    /// [`name`](Self::name), and for a custom finish its roughness: `Custom (60 µm)`, `Custom (0.8 µm)`.
    pub fn label(self) -> String {
        match self {
            Finish::Custom(nm) => format!("Custom ({} µm)", f64::from(nm) / 1000.0),
            other => other.name().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_matches_reference_densities() {
        let d = |id: MaterialId| id.density();
        assert_eq!(d(MaterialId::CARDBOARD), 680.0);
        assert_eq!(d(MaterialId::FIBERGLASS), 1850.0);
        assert_eq!(d(MaterialId::CARBON_FIBER), 1780.0);
        assert_eq!(d(MaterialId::BALSA), 170.0);
        assert_eq!(d(MaterialId::ALUMINUM), 2700.0);
        assert_eq!(MaterialId::RIPSTOP_NYLON.kind(), MaterialKind::Surface);
        assert_eq!(d(MaterialId::RIPSTOP_NYLON), 0.067);
        assert_eq!(d(MaterialId::MYLAR), 0.021);
        assert_eq!(MaterialId::BRAIDED_NYLON_3MM.kind(), MaterialKind::Line);
    }

    #[test]
    fn keys_are_unique_and_round_trip() {
        for m in materials() {
            assert_eq!(MaterialId::from_key(m.id.key()), Some(m.id));
            assert_eq!(materials().iter().filter(|o| o.id == m.id).count(), 1);
            assert_eq!(m.kind == MaterialKind::Bulk, m.default_wall > 0.0, "{}", m.name);
        }
        assert_eq!(MaterialId::from_key("unobtainium"), None);
        let json = serde_json::to_string(&MaterialId::MYLAR).unwrap();
        assert_eq!(json, "\"mylar\"");
        assert_eq!(serde_json::from_str::<MaterialId>(&json).unwrap(), MaterialId::MYLAR);
        assert!(serde_json::from_str::<MaterialId>("\"unobtainium\"").is_err());
    }

    #[test]
    fn every_bulk_material_has_a_sourced_shear_modulus() {
        for m in materials() {
            let bulk = m.kind == MaterialKind::Bulk;
            assert_eq!(bulk, m.shear_modulus > 0.0, "{}", m.name);
            assert_eq!(bulk, !m.shear_source.is_empty(), "{}", m.name);
        }
        // G10 at Bennett's 600 ksi (2023).
        assert!((MaterialId::FIBERGLASS.shear_modulus() - 600_000.0 * 6_894.757).abs() < 0.01e9);
        let g = MaterialId::shear_modulus;
        assert!(g(MaterialId::BALSA) < g(MaterialId::BASSWOOD) && g(MaterialId::BASSWOOD) < g(MaterialId::BIRCH_PLYWOOD));
        assert!(g(MaterialId::BIRCH_PLYWOOD) < g(MaterialId::FIBERGLASS) && g(MaterialId::FIBERGLASS) < g(MaterialId::ALUMINUM));
    }

    #[test]
    fn finishes_are_ordered_by_roughness() {
        let r: Vec<f64> = Finish::ALL.iter().map(|f| f.roughness()).collect();
        assert!(r.windows(2).all(|w| w[0] > w[1]));
        assert_eq!(Finish::default().roughness(), 20e-6);
        assert_eq!(Finish::Polished.name(), "Polished");
    }

    #[test]
    fn a_custom_finish_is_whole_nanometres_in_range_and_labelled() {
        assert_eq!(Finish::custom(60e-6), Finish::Custom(60_000));
        assert_eq!(Finish::custom(60e-6).roughness(), 60e-6, "the same double as the literal, so a custom 60 um flies exactly the roughness the file says");
        assert_eq!(Finish::custom(-1.0), Finish::Custom(0));
        assert_eq!(Finish::custom(f64::NAN), Finish::Custom(0));
        assert_eq!(Finish::custom(1.0), Finish::Custom(Finish::MAX_CUSTOM_NM));
        assert_eq!(Finish::custom(20e-6), Finish::Custom(20_000), "typing 20 um stays custom");
        assert_eq!(Finish::Custom(60_000).label(), "Custom (60 µm)");
        assert_eq!(Finish::Custom(800).label(), "Custom (0.8 µm)");
        assert_eq!(Finish::Custom(12_345).label(), "Custom (12.345 µm)");
        assert_eq!(Finish::Rough.label(), "Rough");
        // A roughness read from a file is a preset when a preset has it, so it is not an unneeded Custom.
        for f in Finish::ALL {
            assert_eq!(Finish::from_roughness(f.roughness()), f);
        }
        assert_eq!(Finish::from_roughness(60e-6), Finish::Custom(60_000));
        assert_eq!(Finish::from_roughness(2e-6), Finish::Custom(2_000));
    }

    #[test]
    fn finishes_serialise_as_the_derived_encoding_and_custom_is_detected() {
        let (json, seen) = sees_custom_finish(|| serde_json::to_string(&[Finish::Rough, Finish::Polished]).unwrap());
        assert_eq!((json.as_str(), seen), ("[\"Rough\",\"Polished\"]", false));
        let (json, seen) = sees_custom_finish(|| serde_json::to_string(&[Finish::Rough, Finish::Custom(60_000)]).unwrap());
        assert_eq!((json.as_str(), seen), ("[\"Rough\",{\"Custom\":60000}]", true));
        assert_eq!(serde_json::from_str::<Finish>("{\"Custom\":60000}").unwrap(), Finish::Custom(60_000));
        assert_eq!(serde_json::from_str::<Finish>("\"SmoothPaint\"").unwrap(), Finish::SmoothPaint);
    }
}
