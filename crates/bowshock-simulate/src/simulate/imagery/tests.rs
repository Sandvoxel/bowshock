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
