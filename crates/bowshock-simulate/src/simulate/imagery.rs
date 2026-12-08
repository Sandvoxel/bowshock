//! Satellite imagery of the launch site under the Simulate Map view and the 3D replay's ground, for a flight whose site has a
//! latitude and longitude.
//!
//! Tiles are Web Mercator (`z/x/y`, 256 px) from the USGS National Map's orthoimagery (public domain; US sites, up to zoom 16)
//! and, outside the US or wherever USGS has no tile, EOX's Sentinel-2 cloudless mosaic (CC BY-NC-SA 4.0; about 10 m, asked for up
//! to zoom 14 and enlarged beyond). Both are credited on screen ([`Imagery::credit`]). Tiles are fetched on worker threads, at most
//! [`MAX_FETCHES`] at a time, with a `Bowshock/<version>` user agent, and kept in a disk cache: a cached tile (or a cached "no
//! tile here") is never fetched again, so a site seen once works offline. A tile that cannot be had is left out: the map shows its
//! plain ground there and the 3D replay its procedural terrain, and [`Imagery::status`] says so in a line.
//!
//! The pad's frame is the flat local one of the simulation: metres east and north of the pad, turned into latitude and longitude
//! on a sphere of the Earth's mean radius (as the summary's landing coordinates are).
//!
//! The Map view asks for the tiles of the region it shows, at the zoom whose pixels best match the screen's. The 3D replay drapes
//! [`GroundImagery`] round the pad: square levels 2 km, 8 km, 32 km and 128 km across (more for a flight that lands farther out),
//! each resampled from the tiles of the zoom that suits its texels, painted as tiles arrive. A landing far from the pad, where those
//! levels are coarser than the provider's best, gets one more level of the finest zoom centred on it ([`Imagery::set_focus`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bowshock_model::Location;
use iced::advanced::image::Handle;

use bowshock_app_core::render::scene::GroundImagery;
use bowshock_ui::widgets::ground_track::{MapTile, Region};

/// The Earth's mean radius (m): the local flat-Earth conversion between the pad's frame and latitude and longitude.
const EARTH_R: f64 = 6_371_000.0;
/// The radius of Web Mercator's sphere (m), which sets the size of its tiles.
const MERCATOR_R: f64 = 6_378_137.0;
/// Pixels along a side of a tile.
pub const TILE_PX: u32 = 256;
/// Most tiles fetched at once.
pub const MAX_FETCHES: usize = 4;
/// Most decoded tiles held for the map (256 KB each); beyond it the oldest no view wants go (they are on disk).
const MAX_TILES: usize = 320;
/// The finest zoom USGS serves.
const USGS_MAX_ZOOM: u8 = 16;
/// The finest zoom asked of EOX: Sentinel-2 is 10 m imagery, so finer tiles would only be enlarged on the server.
const EOX_MAX_ZOOM: u8 = 14;
/// The coarsest zoom asked for.
const MIN_ZOOM: u8 = 2;
/// Most tiles one map view asks for (a coarser zoom is used beyond).
const MAX_VIEW_TILES: usize = 64;
/// Share of the map view's width and height fetched beyond each edge, so a small pan finds its tiles there.
const VIEW_MARGIN: f64 = 0.15;
/// Texels along a side of each 3D ground level.
const LEVEL_TEXELS: u32 = 1024;
/// Half the side (m) of the finest 3D ground level: about 2 m texels, USGS's finest.
const LEVEL0_HALF: f64 = 1024.0;
/// How many times wider each 3D ground level is than the one inside it.
const LEVEL_RATIO: f64 = 4.0;
/// How many 3D ground levels there are at least, and at most (more cover a flight that lands farther out).
const LEVELS: (usize, usize) = (4, 6);
/// A landing at most this share of the outer level's half side from the pad is inside it, clear of its fading edge.
const LEVEL_REACH: f64 = 0.8;

/// Where a tile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The USGS National Map's orthoimagery (`USGSImageryOnly`).
    Usgs,
    /// EOX's Sentinel-2 cloudless 2020 mosaic.
    Eox,
    /// The AWS Terrain Tiles elevation in Mapzen's Terrarium encoding (see [`super::terrain`]).
    Terrarium,
}

impl Source {
    /// The URL of tile `key`.
    fn url(self, key: TileKey) -> String {
        let TileKey { z, x, y } = key;
        match self {
            Source::Usgs => format!("https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/{z}/{y}/{x}"),
            Source::Eox => format!("https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless-2020_3857/default/g/{z}/{y}/{x}.jpg"),
            Source::Terrarium => format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png"),
        }
    }

    /// The cache directory of its tiles.
    fn dir(self) -> &'static str {
        match self {
            Source::Usgs => "usgs",
            Source::Eox => "eox",
            Source::Terrarium => "terrarium",
        }
    }

    /// The credit shown with its imagery.
    pub fn credit(self) -> &'static str {
        match self {
            Source::Usgs => "Imagery: USGS",
            Source::Eox => "Sentinel-2 cloudless by EOX IT Services GmbH (contains modified Copernicus Sentinel data 2020)",
            Source::Terrarium => "Terrain: Mapzen / AWS Terrain Tiles (3DEP, SRTM, GMTED2010, ETOPO1 and others)",
        }
    }
}

/// A Web Mercator tile: zoom, column (from 180° W) and row (from the north).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

/// A tile's pixels: `TILE_PX` × `TILE_PX` RGBA8, rows from the north.
#[derive(Clone)]
pub struct Pixels(pub Vec<u8>);

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pixels({} bytes)", self.0.len())
    }
}

/// What fetching a tile came to.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// The tile, and where it came from.
    Tile(Source, Pixels),
    /// No source has imagery there.
    Missing,
    /// It could not be had now (offline, a server error): why.
    Failed(String),
}

// ---- Geometry ----

/// The latitude and longitude (degrees) of the point `east`, `north` metres from the pad at `site`.
pub fn lat_lon(site: Location, east: f64, north: f64) -> (f64, f64) {
    let lat = site.latitude + (north / EARTH_R).to_degrees();
    let lon = site.longitude + (east / (EARTH_R * site.latitude.to_radians().cos().max(1e-6))).to_degrees();
    (lat.clamp(-89.9, 89.9), (lon + 180.0).rem_euclid(360.0) - 180.0)
}

/// Metres east and north of the pad at `site` of the point at `lat`, `lon` (degrees): the inverse of [`lat_lon`].
pub fn east_north(site: Location, lat: f64, lon: f64) -> (f64, f64) {
    let dlon = (lon - site.longitude + 180.0).rem_euclid(360.0) - 180.0;
    (dlon.to_radians() * EARTH_R * site.latitude.to_radians().cos().max(1e-6), (lat - site.latitude).to_radians() * EARTH_R)
}

/// Where `lat`, `lon` (degrees) is in the tile grid of zoom `z`: the column and row, with the fraction across the tile.
pub fn tile_xy(lat: f64, lon: f64, z: u8) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    let lat = lat.clamp(-85.0511, 85.0511).to_radians();
    ((lon + 180.0) / 360.0 * n, (1.0 - lat.tan().asinh() / std::f64::consts::PI) / 2.0 * n)
}

/// The latitude and longitude (degrees) of the point `x`, `y` of the tile grid of zoom `z`: the inverse of [`tile_xy`].
pub fn tile_lat_lon(z: u8, x: f64, y: f64) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan().to_degrees();
    (lat, x / n * 360.0 - 180.0)
}

/// Metres a tile pixel of zoom `z` spans at latitude `lat`.
pub fn metres_per_px(lat: f64, z: u8) -> f64 {
    std::f64::consts::TAU * MERCATOR_R * lat.to_radians().cos() / (f64::from(TILE_PX) * f64::from(1u32 << z))
}

/// The zoom whose pixels at latitude `lat` come nearest `metres` per pixel, between [`MIN_ZOOM`] and `max`.
pub fn zoom_for(lat: f64, metres: f64, max: u8) -> u8 {
    let exact = (metres_per_px(lat, 0) / metres.max(1e-3)).log2();
    (exact.round().max(0.0) as u8).clamp(MIN_ZOOM, max)
}

/// Whether `lat`, `lon` lies in a box round the United States (the contiguous states, Alaska, Hawaii, Puerto Rico), where USGS may
/// have imagery.
fn in_us(lat: f64, lon: f64) -> bool {
    const BOXES: [(f64, f64, f64, f64); 4] =
        [(24.0, 50.0, -125.5, -66.0), (51.0, 72.0, -180.0, -129.0), (18.5, 22.5, -160.5, -154.5), (17.5, 18.7, -68.0, -64.5)];
    BOXES.iter().any(|&(s, n, w, e)| (s..=n).contains(&lat) && (w..=e).contains(&lon))
}

/// The finest zoom worth asking for at `site`: USGS's in the United States, EOX's elsewhere.
fn max_zoom(site: Location) -> u8 {
    if in_us(site.latitude, site.longitude) {
        USGS_MAX_ZOOM
    } else {
        EOX_MAX_ZOOM
    }
}

/// The tiles of zoom `z` covering the rectangle from `west` to `east` and `south` to `north` (metres east and north of the pad at
/// `site`), nearest its centre first.
pub(super) fn tiles_over(site: Location, z: u8, west: f64, south: f64, east: f64, north: f64) -> Vec<TileKey> {
    let last = (1u32 << z) - 1;
    let (top, left) = {
        let (lat, lon) = lat_lon(site, west, north);
        let (x, y) = tile_xy(lat, lon, z);
        (y.floor().max(0.0) as u32, x.floor().max(0.0) as u32)
    };
    let (bottom, right) = {
        let (lat, lon) = lat_lon(site, east, south);
        let (x, y) = tile_xy(lat, lon, z);
        ((y.floor().max(0.0) as u32).min(last), (x.floor().max(0.0) as u32).min(last))
    };
    let (cx, cy) = {
        let (lat, lon) = lat_lon(site, (west + east) / 2.0, (south + north) / 2.0);
        tile_xy(lat, lon, z)
    };
    let mut keys: Vec<TileKey> = (top.min(last)..=bottom).flat_map(|y| (left.min(last)..=right).map(move |x| TileKey { z, x, y })).collect();
    let far = |k: &TileKey| (f64::from(k.x) + 0.5 - cx).powi(2) + (f64::from(k.y) + 0.5 - cy).powi(2);
    keys.sort_by(|a, b| far(a).total_cmp(&far(b)));
    keys
}

/// The tiles a map view of `region` needs, nearest its centre first: at the zoom that suits its pixels, coarser while that would
/// take more than [`MAX_VIEW_TILES`].
fn region_tiles(site: Location, region: Region) -> Vec<TileKey> {
    let (mx, my) = ((region.east - region.west) * VIEW_MARGIN, (region.north - region.south) * VIEW_MARGIN);
    let mut z = zoom_for(site.latitude, region.metres_per_px, max_zoom(site));
    loop {
        let keys = tiles_over(site, z, region.west - mx, region.south - my, region.east + mx, region.north + my);
        if keys.len() <= MAX_VIEW_TILES || z <= MIN_ZOOM {
            return keys;
        }
        z -= 1;
    }
}

/// The edges of tile `key` in metres east and north of the pad at `site`: west, south, east, north.
fn tile_bounds(site: Location, key: TileKey) -> (f64, f64, f64, f64) {
    let (north_lat, west_lon) = tile_lat_lon(key.z, f64::from(key.x), f64::from(key.y));
    let (south_lat, east_lon) = tile_lat_lon(key.z, f64::from(key.x + 1), f64::from(key.y + 1));
    let (w, n) = east_north(site, north_lat, west_lon);
    let (e, s) = east_north(site, south_lat, east_lon);
    (w, s, e, n)
}

// ---- Fetching ----

/// What one source has for a tile.
pub(super) enum Got {
    /// The image as served.
    Bytes(Vec<u8>),
    /// Nothing there.
    Absent,
    /// It could not be asked (offline, a server error): why.
    Failed(String),
}

/// The HTTP client every fetch shares (one connection pool), identifying the app.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(concat!("Bowshock/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
});

/// The cache file of tile `key` of `source` under `cache` (`none` is the extension of the mark left where there is no tile).
fn cache_file(cache: &Path, source: Source, key: TileKey, extension: &str) -> PathBuf {
    cache.join(source.dir()).join(key.z.to_string()).join(key.x.to_string()).join(format!("{}.{extension}", key.y))
}

/// Writes `bytes` to `file` (making its directory) through a temporary file, so a reader never sees half a tile. A cache that cannot
/// be written is no reason to fail the fetch.
fn store(file: &Path, bytes: &[u8]) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let Some(dir) = file.parent() else { return };
    let tmp = dir.join(format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let written = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&tmp, bytes)).and_then(|()| std::fs::rename(&tmp, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Tile `key` of `source`: from `cache` when it is there, else downloaded (when `network`) and kept there.
pub(super) fn get(source: Source, key: TileKey, cache: Option<&Path>, network: bool) -> Got {
    if let Some(cache) = cache {
        if let Ok(bytes) = std::fs::read(cache_file(cache, source, key, "tile")) {
            return Got::Bytes(bytes);
        }
        if cache_file(cache, source, key, "none").exists() {
            return Got::Absent;
        }
    }
    if !network {
        return Got::Failed("not downloaded yet".to_string());
    }
    let mut response = match AGENT.get(&source.url(key)).call() {
        Ok(response) => response,
        Err(e) => return Got::Failed(e.to_string()),
    };
    match response.status().as_u16() {
        200 => match response.body_mut().read_to_vec() {
            Ok(bytes) if image::guess_format(&bytes).is_ok() => {
                if let Some(cache) = cache {
                    store(&cache_file(cache, source, key, "tile"), &bytes);
                }
                Got::Bytes(bytes)
            }
            Ok(_) => Got::Failed("the server sent something other than an image".to_string()),
            Err(e) => Got::Failed(e.to_string()),
        },
        // A tile outside the source's coverage.
        204 | 404 => {
            if let Some(cache) = cache {
                store(&cache_file(cache, source, key, "none"), &[]);
            }
            Got::Absent
        }
        status => Got::Failed(format!("the tile server answered {status}")),
    }
}

/// `bytes` (an image of tile `from`) decoded as tile `to`'s pixels: `to` is `from` or inside it (a finer zoom), cut out and
/// enlarged. `None` when the bytes are no image.
fn decode(bytes: &[u8], from: TileKey, to: TileKey) -> Option<Vec<u8>> {
    let mut img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let shift = to.z.checked_sub(from.z)?;
    if shift > 0 {
        let side = (img.width() >> shift).max(1);
        let (dx, dy) = ((to.x - (from.x << shift)) * side, (to.y - (from.y << shift)) * side);
        img = image::imageops::crop_imm(&img, dx, dy, side, side).to_image();
    }
    if img.dimensions() != (TILE_PX, TILE_PX) {
        img = image::imageops::resize(&img, TILE_PX, TILE_PX, image::imageops::FilterType::Triangle);
    }
    Some(img.into_raw())
}

/// Fetches tile `key`: from USGS in the United States up to its finest zoom, else (or where USGS has no tile) from EOX, cut out of
/// a coarser EOX tile beyond [`EOX_MAX_ZOOM`]. Reads `cache` first and downloads only when `network`. Blocks: call it off the UI
/// thread.
pub fn fetch(key: TileKey, cache: Option<&Path>, network: bool) -> Outcome {
    let (lat, lon) = tile_lat_lon(key.z, f64::from(key.x) + 0.5, f64::from(key.y) + 0.5);
    let mut failure = None;
    if key.z <= USGS_MAX_ZOOM && in_us(lat, lon) {
        match get(Source::Usgs, key, cache, network) {
            Got::Bytes(bytes) => match decode(&bytes, key, key) {
                Some(rgba) => return Outcome::Tile(Source::Usgs, Pixels(rgba)),
                None => failure = Some("USGS sent a tile that is not an image".to_string()),
            },
            Got::Absent => {}
            Got::Failed(e) => failure = Some(e),
        }
    }
    let z = key.z.min(EOX_MAX_ZOOM);
    let parent = TileKey { z, x: key.x >> (key.z - z), y: key.y >> (key.z - z) };
    match get(Source::Eox, parent, cache, network) {
        Got::Bytes(bytes) => match decode(&bytes, parent, key) {
            Some(rgba) => Outcome::Tile(Source::Eox, Pixels(rgba)),
            None => Outcome::Failed("EOX sent a tile that is not an image".to_string()),
        },
        Got::Absent => failure.map_or(Outcome::Missing, Outcome::Failed),
        Got::Failed(e) => Outcome::Failed(failure.unwrap_or(e)),
    }
}

// ---- The 3D ground ----

/// Every [`GroundImagery`] and layer revision is new: one counter for both.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The 3D replay's ground imagery for one site, as its tiles arrive.
#[derive(Debug)]
struct Atlas {
    ground: Arc<GroundImagery>,
    /// The tile zoom each level is resampled from.
    zooms: Vec<u8>,
    /// The tiles already painted in (they are not fetched again for it).
    painted: HashSet<TileKey>,
    /// Where the 3D view was asked to look closely (a landing, m east and north of the pad), when it was.
    asked: Option<(f64, f64)>,
    /// The extra finest level laid over it when the levels there are coarser than the provider's best.
    focus: Option<Focus>,
    /// The tiles painted into the focus level.
    painted_focus: HashSet<TileKey>,
}

/// A level of the provider's finest zoom laid over the concentric ones, centred where the 3D view looks (`east`, `north` m from the
/// pad), `LEVEL_TEXELS` texels across and [`LEVEL0_HALF`] m either side of its centre, as the finest concentric level is round the pad.
#[derive(Debug, Clone, Copy)]
struct Focus {
    east: f64,
    north: f64,
    /// The tile zoom it is resampled from.
    zoom: u8,
}

impl Atlas {
    /// Empty levels round the pad at `site`, enough of them that the outer one covers `reach` metres from the pad, and a finest
    /// level round `asked` (m east and north of the pad) when the concentric level there is coarser than the provider's best.
    fn new(site: Location, levels: usize, asked: Option<(f64, f64)>) -> Atlas {
        let size = LEVEL_TEXELS;
        let best = max_zoom(site);
        let zooms: Vec<u8> = (0..levels).map(|k| zoom_for(site.latitude, 2.0 * level_half(k) / f64::from(size), best)).collect();
        let focus = asked.and_then(|(east, north)| {
            let reach = east.abs().max(north.abs());
            let covering = (0..levels).find(|&k| reach < level_half(k) * LEVEL_REACH).unwrap_or(levels - 1);
            (zooms[covering] < best).then_some(Focus { east, north, zoom: best })
        });
        let blank = || (next_id(), Arc::new(vec![0u8; (size * size * 4) as usize]));
        let layers = (0..levels + usize::from(focus.is_some())).map(|_| blank()).collect();
        let ground = GroundImagery {
            id: next_id(),
            size,
            half: LEVEL0_HALF as f32,
            ratio: LEVEL_RATIO as f32,
            layers,
            focus: focus.map(|f| [f.east as f32, f.north as f32]),
        };
        Atlas { ground: Arc::new(ground), zooms, painted: HashSet::new(), asked, focus, painted_focus: HashSet::new() }
    }

    /// The tiles the levels still need, the finest level's first and each level's nearest the pad first. A coarser level leaves
    /// out the tiles the finer level inside it covers.
    fn wanted(&self, site: Location) -> Vec<TileKey> {
        let mut keys = Vec::new();
        for (k, &z) in self.zooms.iter().enumerate() {
            let half = level_half(k);
            let inner = if k == 0 { 0.0 } else { level_half(k - 1) * 0.9 };
            for key in tiles_over(site, z, -half, -half, half, half) {
                let (w, s, e, n) = tile_bounds(site, key);
                let covered = w > -inner && e < inner && s > -inner && n < inner;
                if !covered && !self.painted.contains(&key) && !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        if let Some(f) = self.focus {
            let h = LEVEL0_HALF;
            for key in tiles_over(site, f.zoom, f.east - h, f.north - h, f.east + h, f.north + h) {
                if !self.painted_focus.contains(&key) && !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        keys
    }

    /// Paints tile `key`'s pixels `rgba` into every level resampled from its zoom, the focus level included.
    fn paint(&mut self, site: Location, key: TileKey, rgba: &[u8]) {
        let levels: Vec<usize> = self.zooms.iter().enumerate().filter(|(_, z)| **z == key.z).map(|(k, _)| k).collect();
        let focus = self.focus.filter(|f| f.zoom == key.z);
        if levels.is_empty() && focus.is_none() {
            return;
        }
        let ground = Arc::make_mut(&mut self.ground);
        let size = ground.size;
        if !levels.is_empty() {
            self.painted.insert(key);
        }
        for k in levels {
            let (revision, texels) = &mut ground.layers[k];
            if paint_level(Arc::make_mut(texels).as_mut_slice(), size, level_half(k), (0.0, 0.0), site, key, rgba) {
                *revision = next_id();
            }
        }
        if let Some(f) = focus {
            self.painted_focus.insert(key);
            let (revision, texels) = &mut ground.layers[self.zooms.len()];
            if paint_level(Arc::make_mut(texels).as_mut_slice(), size, LEVEL0_HALF, (f.east, f.north), site, key, rgba) {
                *revision = next_id();
            }
        }
    }
}

/// Half the side (m) of 3D ground level `k`.
fn level_half(k: usize) -> f64 {
    LEVEL0_HALF * LEVEL_RATIO.powi(k as i32)
}

/// How many 3D ground levels cover a flight that lands up to `reach` metres from the pad.
fn levels_for(reach: f64) -> usize {
    let mut n = LEVELS.0;
    while n < LEVELS.1 && level_half(n - 1) * LEVEL_REACH < reach {
        n += 1;
    }
    n
}

/// Resamples tile `key` (`rgba`, [`TILE_PX`] square) into `texels`, a level `size` texels and `2 × half` metres square round the
/// point `centre` (metres east and north of the pad at `site`; the pad for the concentric levels), rows from the north-west corner,
/// premultiplying by the tile's alpha. Whether any texel lies in the tile.
fn paint_level(texels: &mut [u8], size: u32, half: f64, centre: (f64, f64), site: Location, key: TileKey, rgba: &[u8]) -> bool {
    let step = 2.0 * half / f64::from(size);
    let px = f64::from(TILE_PX);
    // Each texel's column depends only on its east, its row only on its north: the tile's pixel coordinate per column and per row.
    let columns: Vec<(usize, f64)> = (0..size as usize)
        .filter_map(|i| {
            let (_, lon) = lat_lon(site, centre.0 - half + (i as f64 + 0.5) * step, centre.1);
            let x = tile_xy(site.latitude, lon, key.z).0 - f64::from(key.x);
            (0.0..1.0).contains(&x).then_some((i, x * px - 0.5))
        })
        .collect();
    let rows: Vec<(usize, f64)> = (0..size as usize)
        .filter_map(|j| {
            let (lat, _) = lat_lon(site, centre.0, centre.1 + half - (j as f64 + 0.5) * step);
            let y = tile_xy(lat, site.longitude, key.z).1 - f64::from(key.y);
            (0.0..1.0).contains(&y).then_some((j, y * px - 0.5))
        })
        .collect();
    if columns.is_empty() || rows.is_empty() {
        return false;
    }
    let last = f64::from(TILE_PX - 1);
    let at = |x: usize, y: usize, c: usize| f64::from(rgba[(y * TILE_PX as usize + x) * 4 + c]);
    for &(j, y) in &rows {
        let y = y.clamp(0.0, last);
        let (y0, fy) = (y.floor() as usize, y.fract());
        let y1 = (y0 + 1).min(last as usize);
        for &(i, x) in &columns {
            let x = x.clamp(0.0, last);
            let (x0, fx) = (x.floor() as usize, x.fract());
            let x1 = (x0 + 1).min(last as usize);
            let sample = |c: usize| (at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx) * (1.0 - fy) + (at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx) * fy;
            let alpha = sample(3);
            let out = (j * size as usize + i) * 4;
            for c in 0..3 {
                texels[out + c] = (sample(c) * alpha / 255.0).round() as u8;
            }
            texels[out + 3] = alpha.round() as u8;
        }
    }
    true
}

// ---- The store ----

/// What is known of a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// Being fetched.
    Loading,
    /// In [`Imagery::tiles`]; the number is its arrival (older tiles are dropped first).
    Ready(u64),
    /// No source has imagery there.
    Missing,
    /// It could not be had; not asked again for this site.
    Failed,
}

/// The imagery of the current site: the tiles fetched, the 3D ground made from them and what is on its way.
#[derive(Debug, Default)]
pub struct Imagery {
    /// The site, `None` when imagery is off or the flight has no location.
    site: Option<Location>,
    /// Bumped with every new site: fetches started for an earlier one are ignored when they land.
    serial: u64,
    slots: HashMap<TileKey, Slot>,
    /// The tiles held for the map, coarse first (each zoom over the coarser ones); [`Imagery::keys`] names them.
    tiles: Vec<MapTile>,
    keys: Vec<TileKey>,
    /// Arrivals so far (the order of [`Slot::Ready`]).
    arrivals: u64,
    /// The region the Map view last reported showing.
    map: Option<Region>,
    /// The tiles the map wanted at the last request (kept when the store is trimmed).
    map_wanted: HashSet<TileKey>,
    /// The 3D ground, once the 3D view has shown this site.
    atlas: Option<Atlas>,
    /// Where the 3D view looks closely (m east and north of the pad): the landing the 3D ground gets a finest level round.
    focus: Option<(f64, f64)>,
    /// Fetches running (for any site).
    in_flight: usize,
    /// Which sources the tiles came from: USGS, EOX.
    used: [bool; 2],
    /// Why the last tile that could not be had failed, and how many have.
    failure: Option<String>,
    failed: usize,
}

impl Imagery {
    /// Shows `site` (`None`: no imagery). A different site drops everything held for the last one.
    pub fn set_site(&mut self, site: Option<Location>) {
        if site == self.site {
            return;
        }
        *self = Imagery { site, serial: self.serial + 1, in_flight: self.in_flight, map: self.map, ..Imagery::default() };
    }

    /// Whether imagery is shown: it is switched on and the site has a location.
    pub fn is_on(&self) -> bool {
        self.site.is_some()
    }

    /// The serial fetches for the current site carry.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The region the Map view last reported, if it has.
    pub fn map_region(&self) -> Option<Region> {
        self.map
    }

    /// Records the region the Map view shows.
    pub fn set_map_region(&mut self, region: Region) {
        self.map = Some(region);
    }

    /// The point (metres east and north of the pad) the 3D ground should be sharpest at: a landing far from the pad, where the
    /// levels round the pad are coarser than the provider's best. `None` for none.
    pub fn set_focus(&mut self, focus: Option<(f64, f64)>) {
        self.focus = focus;
    }

    /// The tiles to fetch now, marked as on their way: those of `map` (the region the Map view shows, when it shows) first, then
    /// those the 3D ground still needs when the 3D view shows (`ground`: how far from the pad the flights land, m). No more than
    /// [`MAX_FETCHES`] run at once, counting `busy` other fetches (the terrain's); a tile held, on its way, missing or failed is not
    /// asked for again.
    pub fn request(&mut self, map: Option<Region>, ground: Option<f64>, busy: usize) -> Vec<TileKey> {
        let Some(site) = self.site else { return Vec::new() };
        let mut wanted = map.map(|r| region_tiles(site, r)).unwrap_or_default();
        self.map_wanted = wanted.iter().copied().collect();
        if let Some(reach) = ground {
            let levels = levels_for(reach);
            if self.atlas.as_ref().is_none_or(|a| a.zooms.len() != levels || a.asked != self.focus) {
                self.atlas = Some(self.new_atlas(site, levels));
            }
            wanted.extend(self.atlas.as_ref().map(|a| a.wanted(site)).unwrap_or_default());
        }
        let mut start = Vec::new();
        for key in wanted {
            if self.in_flight + busy + start.len() >= MAX_FETCHES {
                break;
            }
            if let std::collections::hash_map::Entry::Vacant(slot) = self.slots.entry(key) {
                slot.insert(Slot::Loading);
                start.push(key);
            }
        }
        self.in_flight += start.len();
        start
    }

    /// How many fetches are running (for any site).
    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    /// A 3D ground of `levels` levels for `site`, with the tiles already held painted in.
    fn new_atlas(&self, site: Location, levels: usize) -> Atlas {
        let mut atlas = Atlas::new(site, levels, self.focus);
        for (key, tile) in self.keys.iter().zip(&self.tiles) {
            if let Handle::Rgba { pixels, .. } = &tile.handle {
                atlas.paint(site, *key, pixels);
            }
        }
        atlas
    }

    /// A fetch landed: tile `key`, started for the site of `serial`, came to `outcome` (`None`: its worker died).
    pub fn arrived(&mut self, serial: u64, key: TileKey, outcome: Option<Outcome>) {
        self.in_flight = self.in_flight.saturating_sub(1);
        let Some(site) = self.site.filter(|_| serial == self.serial) else { return };
        match outcome {
            Some(Outcome::Tile(source, Pixels(rgba))) => {
                self.used[usize::from(source == Source::Eox)] = true;
                if let Some(atlas) = &mut self.atlas {
                    atlas.paint(site, key, &rgba);
                }
                let (west, south, east, north) = tile_bounds(site, key);
                let at = self.keys.partition_point(|k| k.z <= key.z);
                self.keys.insert(at, key);
                self.tiles.insert(at, MapTile { west, south, east, north, handle: Handle::from_rgba(TILE_PX, TILE_PX, rgba) });
                self.arrivals += 1;
                self.slots.insert(key, Slot::Ready(self.arrivals));
                self.trim();
            }
            Some(Outcome::Missing) => {
                self.slots.insert(key, Slot::Missing);
            }
            Some(Outcome::Failed(why)) => self.fail(key, why),
            None => self.fail(key, "the download stopped".to_string()),
        }
    }

    /// Records that tile `key` could not be had, and why.
    fn fail(&mut self, key: TileKey, why: String) {
        self.slots.insert(key, Slot::Failed);
        self.failed += 1;
        self.failure = Some(why);
    }

    /// Drops the oldest tiles the map does not want while more than [`MAX_TILES`] are held (they are still on disk, and those the 3D
    /// ground used are painted in).
    fn trim(&mut self) {
        while self.tiles.len() > MAX_TILES {
            let oldest = (0..self.keys.len()).filter(|&i| !self.map_wanted.contains(&self.keys[i])).min_by_key(|&i| match self.slots.get(&self.keys[i]) {
                Some(Slot::Ready(n)) => *n,
                _ => 0,
            });
            let Some(i) = oldest else { return };
            let key = self.keys.remove(i);
            self.tiles.remove(i);
            self.slots.remove(&key);
        }
    }

    /// The tiles held for the map, coarse first.
    pub fn map_tiles(&self) -> &[MapTile] {
        &self.tiles
    }

    /// The 3D ground's imagery, once the 3D view has shown this site.
    pub fn ground(&self) -> Option<Arc<GroundImagery>> {
        self.atlas.as_ref().map(|a| a.ground.clone())
    }

    /// The credit of the sources of the tiles shown, `None` before any has arrived.
    pub fn credit(&self) -> Option<String> {
        let credits: Vec<&str> = [Source::Usgs, Source::Eox].into_iter().zip(self.used).filter(|(_, used)| *used).map(|(s, _)| s.credit()).collect();
        (!credits.is_empty()).then(|| credits.join(" · "))
    }

    /// A line on how the imagery is doing, when there is something to say: still loading, or tiles that could not be had.
    pub fn status(&self) -> Option<String> {
        self.site?;
        let loading = self.slots.values().any(|s| *s == Slot::Loading);
        match (&self.failure, loading) {
            (_, true) => Some("Loading satellite imagery…".to_string()),
            (Some(why), false) if self.tiles.is_empty() && self.atlas.as_ref().is_none_or(|a| a.painted.is_empty()) => {
                Some(format!("Satellite imagery unavailable ({why})"))
            }
            (Some(_), false) => Some(format!("{} satellite tiles could not be loaded", self.failed)),
            (None, false) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cape Canaveral, where the user's Florida flights launch.
    const FLORIDA: Location = Location { latitude: 28.61, longitude: -80.60 };

    /// A tile of one colour.
    fn solid(rgba: [u8; 4]) -> Vec<u8> {
        rgba.repeat((TILE_PX * TILE_PX) as usize)
    }

    #[test]
    fn the_pads_frame_and_the_tile_grid_round_trip() {
        let (lat, lon) = lat_lon(FLORIDA, 1500.0, -800.0);
        let (e, n) = east_north(FLORIDA, lat, lon);
        assert!((e - 1500.0).abs() < 1e-6 && (n + 800.0).abs() < 1e-6, "{e} {n}");
        let (x, y) = tile_xy(lat, lon, 15);
        let (lat2, lon2) = tile_lat_lon(15, x, y);
        assert!((lat2 - lat).abs() < 1e-9 && (lon2 - lon).abs() < 1e-9);
        // The tile fetched by hand when the service was checked.
        let (x, y) = tile_xy(FLORIDA.latitude, FLORIDA.longitude, 15);
        assert_eq!((x as u32, y as u32), (9047, 13664));
        // About 2.1 m pixels at zoom 16 at that latitude, so a 2 m view asks for zoom 16; USGS stops there, EOX at 14.
        assert!((metres_per_px(FLORIDA.latitude, 16) - 2.10).abs() < 0.01);
        assert_eq!(zoom_for(FLORIDA.latitude, 2.0, max_zoom(FLORIDA)), 16);
        assert_eq!(zoom_for(FLORIDA.latitude, 0.1, max_zoom(FLORIDA)), 16);
        let paris = Location { latitude: 48.85, longitude: 2.35 };
        assert_eq!(zoom_for(paris.latitude, 0.1, max_zoom(paris)), EOX_MAX_ZOOM);
        assert_eq!(zoom_for(FLORIDA.latitude, 1e6, 16), MIN_ZOOM);
    }

    #[test]
    fn a_map_view_asks_for_a_bounded_set_of_tiles_nearest_first() {
        let region = Region { west: -900.0, south: -600.0, east: 900.0, north: 600.0, metres_per_px: 2.0 };
        let keys = region_tiles(FLORIDA, region);
        assert!(!keys.is_empty() && keys.len() <= MAX_VIEW_TILES);
        let (x, y) = tile_xy(FLORIDA.latitude, FLORIDA.longitude, keys[0].z);
        assert_eq!((keys[0].x, keys[0].y), (x as u32, y as u32), "the pad's tile comes first");
        // A huge view falls back to a coarser zoom rather than asking for thousands of tiles.
        let wide = Region { west: -2e6, south: -2e6, east: 2e6, north: 2e6, metres_per_px: 2.0 };
        let keys = region_tiles(FLORIDA, wide);
        assert!(keys.len() <= MAX_VIEW_TILES && keys[0].z < 16);
    }

    #[test]
    fn fetches_are_capped_and_tiles_land_on_the_map_with_their_credit() {
        let mut imagery = Imagery::default();
        imagery.set_site(Some(FLORIDA));
        let region = Region { west: -900.0, south: -600.0, east: 900.0, north: 600.0, metres_per_px: 2.0 };
        let first = imagery.request(Some(region), None, 0);
        assert_eq!(first.len(), MAX_FETCHES);
        assert!(imagery.request(Some(region), None, 0).is_empty(), "no more until one lands");
        let mut shared = Imagery::default();
        shared.set_site(Some(FLORIDA));
        assert_eq!(shared.request(Some(region), None, MAX_FETCHES - 1).len(), 1, "the terrain's fetches take their share of the cap");
        assert_eq!(imagery.status().as_deref(), Some("Loading satellite imagery…"));
        let serial = imagery.serial();
        imagery.arrived(serial, first[0], Some(Outcome::Tile(Source::Usgs, Pixels(solid([200, 0, 0, 255])))));
        let tile = &imagery.map_tiles()[0];
        assert!(tile.west <= 0.0 && tile.east >= 0.0 && tile.south <= 0.0 && tile.north >= 0.0, "the pad's tile covers the pad");
        assert_eq!(imagery.credit().as_deref(), Some("Imagery: USGS"));
        let next = imagery.request(Some(region), None, 0);
        assert_eq!(next.len(), 1, "one slot freed");
        assert_eq!(imagery.in_flight(), MAX_FETCHES);
        assert!(!first.contains(&next[0]));
        // The rest fail (offline): what is there stays, the status says what is missing.
        for key in first[1..].iter().chain(&next) {
            imagery.arrived(serial, *key, Some(Outcome::Failed("offline".to_string())));
        }
        imagery.arrived(serial, first[0], Some(Outcome::Missing));
        assert_eq!(imagery.status().as_deref(), Some("4 satellite tiles could not be loaded"));
    }

    #[test]
    fn a_new_site_drops_the_old_one_and_ignores_its_late_tiles() {
        let mut imagery = Imagery::default();
        imagery.set_site(Some(FLORIDA));
        let keys = imagery.request(None, Some(500.0), 0);
        let old = imagery.serial();
        imagery.set_site(Some(Location { latitude: 35.347, longitude: -117.81 }));
        assert!(imagery.ground().is_none() && imagery.map_tiles().is_empty());
        // The old site's fetches still count against the cap until they land, then are dropped.
        assert!(imagery.request(None, Some(500.0), 0).is_empty());
        for key in keys {
            imagery.arrived(old, key, Some(Outcome::Tile(Source::Eox, Pixels(solid([0, 0, 255, 255])))));
        }
        assert!(imagery.map_tiles().is_empty() && imagery.credit().is_none());
        assert_eq!(imagery.request(None, Some(500.0), 0).len(), MAX_FETCHES);
        imagery.set_site(None);
        assert!(imagery.status().is_none() && imagery.request(None, Some(500.0), 0).is_empty());
    }

    #[test]
    fn a_landing_far_from_the_pad_gets_a_finest_level_of_its_own() {
        // 3 km out is on the 8 km level (about 8 m texels); USGS has 2 m tiles, so a level of them is laid round the landing.
        let site = FLORIDA;
        let atlas = Atlas::new(site, 4, Some((3000.0, -500.0)));
        let focus = atlas.focus.expect("a focus level");
        assert_eq!(focus.zoom, USGS_MAX_ZOOM);
        assert_eq!(atlas.ground.layers.len(), 5);
        assert_eq!(atlas.ground.focus, Some([3000.0, -500.0]));
        let wanted = atlas.wanted(site);
        let (east, north) = (3000.0, -500.0);
        assert!(
            wanted.iter().any(|k| k.z == USGS_MAX_ZOOM && {
                let (w, s, e, n) = tile_bounds(site, *k);
                w <= east && e >= east && s <= north && n >= north
            }),
            "the landing's own tile is wanted at the finest zoom"
        );
        // Inside the finest concentric level there is nothing finer to lay, nor where the provider has no finer zoom.
        assert!(Atlas::new(site, 4, Some((300.0, 0.0))).focus.is_none());
        assert!(Atlas::new(Location { latitude: 48.85, longitude: 2.35 }, 4, Some((3000.0, 0.0))).focus.is_none());
        // A tile of the finest zoom lands in the focus layer, not only in the concentric ones.
        let mut atlas = atlas;
        let key = wanted
            .iter()
            .copied()
            .find(|k| {
                let (w, s, e, n) = tile_bounds(site, *k);
                k.z == USGS_MAX_ZOOM && w <= east && e >= east && s <= north && n >= north
            })
            .unwrap();
        let before = atlas.ground.layers[4].0;
        atlas.paint(site, key, &solid([10, 200, 30, 255]));
        assert_ne!(atlas.ground.layers[4].0, before, "the focus layer changed");
        assert!(atlas.ground.layers[4].1.chunks(4).any(|t| t[3] == 255));
    }

    #[test]
    fn the_3d_ground_paints_tiles_where_they_lie_round_the_pad() {
        let mut imagery = Imagery::default();
        imagery.set_site(Some(FLORIDA));
        let keys = imagery.request(None, Some(500.0), 0);
        let ground = imagery.ground().expect("the 3D view makes the ground");
        assert_eq!(ground.layers.len(), LEVELS.0);
        assert!(ground.layers.iter().all(|(_, t)| t.iter().all(|&b| b == 0)), "nothing until tiles land");
        // The first tile asked for is the finest level's, under the pad.
        assert_eq!(keys[0].z, 16);
        imagery.arrived(imagery.serial(), keys[0], Some(Outcome::Tile(Source::Usgs, Pixels(solid([10, 200, 30, 255])))));
        let ground = imagery.ground().unwrap();
        let size = ground.size as usize;
        let texel = |x: usize, y: usize| &ground.layers[0].1[(y * size + x) * 4..(y * size + x) * 4 + 4];
        let (w, s, e, n) = tile_bounds(FLORIDA, keys[0]);
        // The texel at the pad (the level's centre) lies in the tile; one at the level's corner, a kilometre off, does not.
        assert!(w < 0.0 && e > 0.0 && s < 0.0 && n > 0.0);
        assert_eq!(texel(size / 2, size / 2), &[10, 200, 30, 255]);
        assert_eq!(texel(0, 0), &[0, 0, 0, 0]);
        // A painted tile is not asked for again; the coarser levels' layers are untouched (the tile is of another zoom).
        assert!(!imagery.atlas.as_ref().unwrap().wanted(FLORIDA).contains(&keys[0]));
        assert!(ground.layers[1].1.iter().all(|&b| b == 0));
        // A flight landing 100 km out gets more levels.
        assert!(levels_for(100_000.0) > LEVELS.0 && levels_for(1e9) == LEVELS.1);
    }

    #[test]
    fn a_coarser_eox_tile_is_cut_down_to_the_finer_tile_asked_for() {
        // Four quadrants of four colours.
        let img = image::RgbaImage::from_fn(TILE_PX, TILE_PX, |x, y| match (x < 128, y < 128) {
            (true, true) => image::Rgba([255, 0, 0, 255]),
            (false, true) => image::Rgba([0, 255, 0, 255]),
            (true, false) => image::Rgba([0, 0, 255, 255]),
            (false, false) => image::Rgba([255, 255, 0, 255]),
        });
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let parent = TileKey { z: 14, x: 100, y: 200 };
        // The south-east child of the parent: the yellow quadrant, enlarged to a whole tile.
        let child = TileKey { z: 15, x: 201, y: 401 };
        let rgba = decode(png.get_ref(), parent, child).unwrap();
        assert_eq!(rgba.len(), (TILE_PX * TILE_PX * 4) as usize);
        assert_eq!(&rgba[..4], &[255, 255, 0, 255]);
        assert_eq!(&rgba[rgba.len() - 4..], &[255, 255, 0, 255]);
        assert!(decode(b"not an image", parent, parent).is_none());
    }

    #[test]
    fn the_disk_cache_answers_offline_and_remembers_where_there_is_no_tile() {
        let dir = std::env::temp_dir().join(format!("bowshock-imagery-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let key = TileKey { z: 15, x: 9047, y: 13664 };
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(TILE_PX, TILE_PX, image::Rgba([1, 2, 3, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        // Nothing cached and no network: a failure, nothing asked of a server.
        assert!(matches!(fetch(key, Some(&dir), false), Outcome::Failed(_)));
        store(&cache_file(&dir, Source::Usgs, key, "tile"), png.get_ref());
        match fetch(key, Some(&dir), false) {
            Outcome::Tile(Source::Usgs, Pixels(rgba)) => assert_eq!(&rgba[..4], &[1, 2, 3, 255]),
            other => panic!("expected the cached USGS tile, got {other:?}"),
        }
        // Where USGS has no tile (a mark in the cache), EOX's (cut from its zoom-14 tile) is used.
        let sea = TileKey { z: 15, x: 9050, y: 13664 };
        store(&cache_file(&dir, Source::Usgs, sea, "none"), &[]);
        store(&cache_file(&dir, Source::Eox, TileKey { z: 14, x: 4525, y: 6832 }, "tile"), png.get_ref());
        assert!(matches!(fetch(sea, Some(&dir), false), Outcome::Tile(Source::Eox, _)));
        store(&cache_file(&dir, Source::Eox, TileKey { z: 14, x: 4525, y: 6832 }, "none"), &[]);
        let _ = std::fs::remove_file(cache_file(&dir, Source::Eox, TileKey { z: 14, x: 4525, y: 6832 }, "tile"));
        assert!(matches!(fetch(sea, Some(&dir), false), Outcome::Missing));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
