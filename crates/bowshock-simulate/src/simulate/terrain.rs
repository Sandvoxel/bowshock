//! Terrain elevation round each launch site: the ground the Simulate flights land on and the 3D replay draws, for flights whose
//! site has a latitude and longitude (Preferences > Appearance > Terrain).
//!
//! Elevations come from the AWS Terrain Tiles (Mapzen's Terrarium PNG tiles, global, no key: height = R × 256 + G + B / 256 −
//! 32768 m), fetched like the satellite imagery ([`super::imagery`]: worker threads, the same cap on fetches at once, the same
//! disk cache, never in a headless drive or a test). Round the pad, four nested squares 2 km, 8 km, 32 km and 128 km across
//! are covered by tiles of the zoom whose pixels come nearest 4 m, 16 m, 64 m and 256 m (USGS 3DEP in the United States, SRTM and
//! others elsewhere). Once every tile a site needs has arrived (or is known missing, or failed), its [`Terrain`] is built on a
//! worker thread: the finest square that has data at a point gives its height there (blended into the next coarser one towards
//! its edge, the coarsest into flat ground), sampled at the polar heightfield's points, relative to the pad's own height (which is
//! also offered as the site's altitude). Until then a flight at that site flies over flat ground.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use bowshock_model::Location;
use bowshock_sim::terrain::Terrain;

use super::imagery::{get, lat_lon, tile_xy, tiles_over, zoom_for, Got, Source, TileKey, MAX_FETCHES, TILE_PX};

/// Half the side (m) of the finest square of elevation tiles.
const LEVEL0_HALF: f64 = 1024.0;
/// How many times wider each square is than the one inside it.
const LEVEL_RATIO: f64 = 4.0;
/// How many squares.
const LEVELS: usize = 4;
/// Metres per elevation sample wanted in the finest square (the next ones LEVEL_RATIO times coarser each).
const LEVEL0_SAMPLE: f64 = 4.0;
/// The finest zoom the Terrain Tiles have.
const MAX_ZOOM: u8 = 15;
/// Share of a square's side over which its heights blend into the coarser square round it.
const BLEND: f64 = 0.05;
/// Heights below this (m; deeper than the deepest sea floor) are not data: the tiles' black "no data" pixels (−32768 m) and the
/// ramps resampled from them. They decode to NaN and the coarser squares (or the pad's height) stand in.
const LOWEST: f32 = -11_500.0;

/// Whether the elevation tiles cover `site`: Web Mercator stops short of the poles (85.05°), and the polar mesh needs room
/// round the pad, so sites past 84° latitude fly over flat ground.
pub fn covers(site: Location) -> bool {
    site.latitude.abs() <= 84.0
}

/// A site's key: its latitude and longitude, bit for bit.
pub type SiteKey = (u64, u64);

/// The key of `site`.
pub fn site_key(site: Location) -> SiteKey {
    (site.latitude.to_bits(), site.longitude.to_bits())
}

/// An elevation tile: [`TILE_PX`] × [`TILE_PX`] heights above sea level (m), rows from the north.
#[derive(Clone)]
pub struct Heights(pub Vec<f32>);

impl std::fmt::Debug for Heights {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Heights({} samples)", self.0.len())
    }
}

/// What fetching an elevation tile came to.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// The tile's heights.
    Tile(Heights),
    /// There is no tile there.
    Missing,
    /// It could not be had now: why.
    Failed(String),
}

/// The heights of a Terrarium PNG, NaN where it has no data (`None` when it is not one, or not a whole tile).
pub fn decode(bytes: &[u8]) -> Option<Vec<f32>> {
    let img = image::load_from_memory(bytes).ok()?.to_rgb8();
    if img.dimensions() != (TILE_PX, TILE_PX) {
        return None;
    }
    let height = |p: &image::Rgb<u8>| (f32::from(p[0]) * 256.0 + f32::from(p[1]) + f32::from(p[2]) / 256.0) - 32768.0;
    Some(img.pixels().map(|p| Some(height(p)).filter(|h| *h >= LOWEST).unwrap_or(f32::NAN)).collect())
}

/// Fetches elevation tile `key`, from `cache` first and downloading only when `network`. Blocks: call it off the UI thread.
pub fn fetch(key: TileKey, cache: Option<&Path>, network: bool) -> Outcome {
    match get(Source::Terrarium, key, cache, network) {
        Got::Bytes(bytes) => {
            decode(&bytes).map_or_else(|| Outcome::Failed("the elevation tile is not a Terrarium PNG".to_string()), |h| Outcome::Tile(Heights(h)))
        }
        Got::Absent => Outcome::Missing,
        Got::Failed(why) => Outcome::Failed(why),
    }
}

/// Half the side (m) of square `k`.
fn level_half(k: usize) -> f64 {
    LEVEL0_HALF * LEVEL_RATIO.powi(k as i32)
}

/// The tile zoom of each square at `site`.
fn zooms(site: Location) -> [u8; LEVELS] {
    std::array::from_fn(|k| zoom_for(site.latitude, LEVEL0_SAMPLE * LEVEL_RATIO.powi(k as i32), MAX_ZOOM))
}

/// Every tile `site` needs, the finest square's first and nearest the pad first.
fn wanted(site: Location) -> Vec<TileKey> {
    let mut keys = Vec::new();
    for (k, z) in zooms(site).into_iter().enumerate() {
        let half = level_half(k);
        for key in tiles_over(site, z, -half, -half, half, half) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

/// 0 below `a`, 1 above `b`, smooth between.
fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The height above sea level (m) at `east`, `north` metres from the pad at `site` from `tiles` (each square's zoom in
/// `zooms`): the finest square with data there, blended towards its edge into the coarser ones, the coarsest into `outside`.
fn height_at(site: Location, zooms: &[u8; LEVELS], tiles: &HashMap<TileKey, Arc<Heights>>, east: f64, north: f64, outside: f64) -> f64 {
    let (lat, lon) = lat_lon(site, east, north);
    let mut h = outside;
    for k in (0..LEVELS).rev() {
        let half = level_half(k);
        let edge = (half - east.abs()).min(half - north.abs()) / (2.0 * half);
        if edge <= 0.0 {
            continue;
        }
        if let Some(here) = bilinear(tiles, zooms[k], lat, lon) {
            h += (here - h) * smoothstep(0.0, BLEND, edge);
        }
    }
    h
}

/// The height at `lat`, `lon` from the tiles of zoom `z`, bilinear between the four nearest pixels (across tile edges); `None`
/// where a pixel's tile is missing or the pixel has no data.
fn bilinear(tiles: &HashMap<TileKey, Arc<Heights>>, z: u8, lat: f64, lon: f64) -> Option<f64> {
    let (fx, fy) = tile_xy(lat, lon, z);
    let px = f64::from(TILE_PX);
    let (gx, gy) = (fx * px - 0.5, fy * px - 0.5);
    let (x0, y0) = (gx.floor(), gy.floor());
    let (ax, ay) = (gx - x0, gy - y0);
    let last = (1i64 << z) * i64::from(TILE_PX) - 1;
    let texel = |x: i64, y: i64| {
        let (x, y) = (x.clamp(0, last), y.clamp(0, last));
        let key = TileKey { z, x: (x / i64::from(TILE_PX)) as u32, y: (y / i64::from(TILE_PX)) as u32 };
        let heights = tiles.get(&key)?;
        heights.0.get(((y % i64::from(TILE_PX)) * i64::from(TILE_PX) + x % i64::from(TILE_PX)) as usize).filter(|h| !h.is_nan()).map(|h| f64::from(*h))
    };
    let (x0, y0) = (x0 as i64, y0 as i64);
    let top = texel(x0, y0)? * (1.0 - ax) + texel(x0 + 1, y0)? * ax;
    let bottom = texel(x0, y0 + 1)? * (1.0 - ax) + texel(x0 + 1, y0 + 1)? * ax;
    Some(top * (1.0 - ay) + bottom * ay)
}

/// The terrain of `site` from its elevation `tiles`: heights relative to the pad's, out to the coarsest square's inscribed
/// circle. Takes a moment (hundreds of thousands of samples): call it off the UI thread.
pub fn build(site: Location, tiles: &HashMap<TileKey, Arc<Heights>>) -> Terrain {
    let zooms = zooms(site);
    let base = height_at(site, &zooms, tiles, 0.0, 0.0, 0.0);
    Terrain::sampled(base, level_half(LEVELS - 1), |e, n| height_at(site, &zooms, tiles, e, n, base) - base)
}

/// What is known of one elevation tile of a site.
#[derive(Debug, Clone)]
enum Slot {
    Loading,
    Ready(Arc<Heights>),
    Missing,
    Failed,
}

/// One site's elevation tiles and its terrain.
#[derive(Debug)]
struct Site {
    location: Location,
    slots: HashMap<TileKey, Slot>,
    /// The terrain, once built.
    built: Option<Arc<Terrain>>,
    /// Its terrain is being built on a worker thread.
    building: bool,
    /// Why the last of its tiles that could not be had failed.
    failure: Option<String>,
}

/// The terrain of every launch site the flights use.
#[derive(Debug, Default)]
pub struct Terrains {
    sites: HashMap<SiteKey, Site>,
    /// Fetches running.
    in_flight: usize,
}

impl Terrains {
    /// Keeps the sites in `sites` (others are dropped) and returns the elevation tiles to fetch now, marked as on their way: the
    /// first site's first. No more than [`MAX_FETCHES`] run at once, counting `busy` other fetches (the imagery's).
    pub fn request(&mut self, sites: &[Location], busy: usize) -> Vec<(SiteKey, TileKey)> {
        let keys: Vec<SiteKey> = sites.iter().map(|s| site_key(*s)).collect();
        self.sites.retain(|k, _| keys.contains(k));
        let mut start = Vec::new();
        for site in sites {
            let entry = self.sites.entry(site_key(*site)).or_insert_with(|| Site {
                location: *site,
                slots: HashMap::new(),
                built: None,
                building: false,
                failure: None,
            });
            if entry.built.is_some() {
                continue;
            }
            for key in wanted(*site) {
                if self.in_flight + busy + start.len() >= MAX_FETCHES {
                    break;
                }
                if let std::collections::hash_map::Entry::Vacant(slot) = entry.slots.entry(key) {
                    slot.insert(Slot::Loading);
                    start.push((site_key(*site), key));
                }
            }
        }
        self.in_flight += start.len();
        start
    }

    /// How many fetches are running.
    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    /// A fetch landed: elevation tile `key` of `site` came to `outcome` (`None`: its worker died).
    pub fn arrived(&mut self, site: SiteKey, key: TileKey, outcome: Option<Outcome>) {
        self.in_flight = self.in_flight.saturating_sub(1);
        let Some(entry) = self.sites.get_mut(&site) else { return };
        let slot = match outcome {
            Some(Outcome::Tile(h)) => Slot::Ready(Arc::new(h)),
            Some(Outcome::Missing) => Slot::Missing,
            Some(Outcome::Failed(why)) => {
                entry.failure = Some(why);
                Slot::Failed
            }
            None => {
                entry.failure = Some("the download stopped".to_string());
                Slot::Failed
            }
        };
        entry.slots.insert(key, slot);
    }

    /// The sites whose every tile has come to something (at least one with data) and whose terrain is neither built nor being
    /// built, with their tiles: what to build now. Each is marked as being built.
    pub fn ready_to_build(&mut self) -> Vec<(SiteKey, Location, HashMap<TileKey, Arc<Heights>>)> {
        let mut out = Vec::new();
        for (key, site) in &mut self.sites {
            if site.built.is_some() || site.building {
                continue;
            }
            let all = wanted(site.location);
            if !all.iter().all(|k| site.slots.get(k).is_some_and(|s| !matches!(s, Slot::Loading))) {
                continue;
            }
            let tiles: HashMap<TileKey, Arc<Heights>> =
                site.slots.iter().filter_map(|(k, s)| if let Slot::Ready(h) = s { Some((*k, h.clone())) } else { None }).collect();
            if tiles.is_empty() {
                continue;
            }
            site.building = true;
            out.push((*key, site.location, tiles));
        }
        out
    }

    /// The terrain of `site` was built.
    pub fn built(&mut self, site: SiteKey, terrain: Option<Arc<Terrain>>) {
        if let Some(entry) = self.sites.get_mut(&site) {
            entry.building = false;
            entry.built = terrain;
        }
    }

    /// The terrain of `site`, once built.
    pub fn of(&self, site: Location) -> Option<Arc<Terrain>> {
        self.sites.get(&site_key(site)).and_then(|s| s.built.clone())
    }
}

impl Terrains {
    /// A line on how the terrain of `site` is doing, when there is something to say: still loading, or unavailable (no tile
    /// with data could be had). `None` once it is built.
    pub fn status(&self, site: Location) -> Option<String> {
        let s = self.sites.get(&site_key(site))?;
        if s.built.is_some() {
            return None;
        }
        let settled = !s.building && wanted(s.location).iter().all(|k| s.slots.get(k).is_some_and(|slot| !matches!(slot, Slot::Loading)));
        match (&s.failure, settled) {
            (Some(why), true) => Some(format!("Terrain unavailable ({why}): flat ground")),
            (None, true) => Some("No terrain data here: flat ground".to_string()),
            _ => Some("Loading terrain…".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::imagery;
    use super::*;

    /// Golden, Colorado: hills to the west of the plains.
    const GOLDEN: Location = Location { latitude: 39.75, longitude: -105.2 };

    /// A Terrarium PNG whose every pixel stands `height(x, y)` metres above sea level.
    fn png(height: impl Fn(u32, u32) -> f64) -> Vec<u8> {
        let img = image::RgbImage::from_fn(TILE_PX, TILE_PX, |x, y| {
            let v = height(x, y) + 32768.0;
            let (r, g) = ((v / 256.0).floor(), v.floor() % 256.0);
            image::Rgb([r as u8, g as u8, ((v - v.floor()) * 256.0) as u8])
        });
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_terrarium_tile_decodes_to_metres() {
        let h = decode(&png(|x, y| 1500.0 + f64::from(x) - 0.5 * f64::from(y))).unwrap();
        assert_eq!(h.len(), (TILE_PX * TILE_PX) as usize);
        assert_eq!(h[0], 1500.0);
        assert_eq!(h[3 * TILE_PX as usize + 10], 1508.5);
        // Below sea level too (the Dead Sea, the bottom of the sea).
        assert_eq!(decode(&png(|_, _| -400.25)).unwrap()[7], -400.25);
        assert!(decode(b"no").is_none());
        // The tiles' "no data" black (and anything deeper than any sea) is no height at all, and leaves the square to the
        // coarser ones.
        let hole = decode(&png(|x, _| if x < 2 { -32768.0 } else { 12.0 })).unwrap();
        assert!(hole[0].is_nan() && hole[1].is_nan() && hole[2] == 12.0);
        let key = TileKey { z: 15, x: 6808, y: 12434 };
        let tiles = HashMap::from([(key, Arc::new(Heights(hole)))]);
        let (lat, lon) = imagery::tile_lat_lon(15, f64::from(key.x) + 0.5 / f64::from(TILE_PX), f64::from(key.y) + 0.5);
        assert_eq!(bilinear(&tiles, 15, lat, lon), None);
        let (lat, lon) = imagery::tile_lat_lon(15, f64::from(key.x) + 100.5 / f64::from(TILE_PX), f64::from(key.y) + 0.5);
        assert!((bilinear(&tiles, 15, lat, lon).unwrap() - 12.0).abs() < 1e-6);
    }

    #[test]
    fn a_site_builds_its_terrain_once_every_tile_has_come_to_something() {
        let mut terrains = Terrains::default();
        let mut keys = Vec::new();
        loop {
            let batch = terrains.request(&[GOLDEN], 0);
            assert!(batch.len() <= MAX_FETCHES && terrains.in_flight() <= MAX_FETCHES);
            if batch.is_empty() {
                break;
            }
            // Every tile a plane rising 0.1 m per metre to the east (about 100 m across a kilometre), except one that is missing.
            for (i, (site, key)) in batch.into_iter().enumerate() {
                let outcome = if keys.is_empty() && i == 1 {
                    Outcome::Missing
                } else {
                    let (z, kx, ky) = (key.z, key.x, key.y);
                    let tile = png(move |x, y| {
                        let (lat, lon) = imagery::tile_lat_lon(z, f64::from(kx) + (f64::from(x) + 0.5) / 256.0, f64::from(ky) + (f64::from(y) + 0.5) / 256.0);
                        let (e, _) = imagery::east_north(GOLDEN, lat, lon);
                        1800.0 + 0.1 * e
                    });
                    Outcome::Tile(Heights(decode(&tile).unwrap()))
                };
                assert!(terrains.ready_to_build().is_empty(), "not before every tile has come");
                terrains.arrived(site, key, Some(outcome));
                keys.push(key);
            }
        }
        let mut builds = terrains.ready_to_build();
        assert_eq!(builds.len(), 1);
        assert!(terrains.ready_to_build().is_empty(), "built once");
        let (site, location, tiles) = builds.pop().unwrap();
        let terrain = build(location, &tiles);
        terrains.built(site, Some(Arc::new(terrain)));
        let t = terrains.of(GOLDEN).unwrap();
        assert!((t.base() - 1800.0).abs() < 1.0, "the pad's height above sea level: {}", t.base());
        // A kilometre east the ground is about 100 m up, west 100 m down; the pad is at 0.
        assert_eq!(t.height(0.0, 0.0), 0.0);
        assert!((t.height(1000.0, 0.0) - 100.0).abs() < 3.0, "{}", t.height(1000.0, 0.0));
        assert!((t.height(-1000.0, 300.0) + 100.0).abs() < 3.0, "{}", t.height(-1000.0, 300.0));
        // A site no flight uses any more is dropped.
        assert!(terrains.request(&[], 0).is_empty());
        assert!(terrains.of(GOLDEN).is_none());
    }
}
