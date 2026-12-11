//! The map data behind the Map view and the 3D replay: satellite tiles, elevation tiles and each site's terrain.

use std::sync::Arc;

use iced::Task;

use bowshock_app_core::flight::Spec;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::widgets::ground_track;

use super::{imagery, terrain, CentreView, Message, State};

impl State {
    /// The launch site under the Map view and the 3D replay: the map's flight's (the reference of the flights on show, else the
    /// selected flight's) latitude and longitude, `None` when it has none.
    fn site(&self) -> Option<bowshock_model::Location> {
        self.map_flight().unwrap_or(self.selected_flight()).spec.location
    }

    /// Whether downloaded map data can be had in this session: it downloads, or it has a cache to read (a headless drive or a test
    /// has neither).
    fn maps_available(ctx: &Ctx) -> bool {
        ctx.env.fetch_imagery || ctx.env.imagery_cache.is_some()
    }

    /// The terrain a flight with `spec` flies over now, and whether it flies over flat ground only because that terrain has not
    /// arrived yet. `None` and `false` without a location or with terrain off.
    pub fn terrain_for(&self, ctx: &Ctx, spec: &Spec) -> (Option<Arc<bowshock_sim::terrain::Terrain>>, bool) {
        match Self::terrain_site(ctx, spec.location) {
            Some(site) => {
                let terrain = self.terrains.of(site);
                let waiting = terrain.is_none();
                (terrain, waiting)
            }
            None => (None, false),
        }
    }

    /// `site`, when flights there fly over its terrain: terrain on, a session that downloads or has a cache, and a site the
    /// elevation tiles cover.
    fn terrain_site(ctx: &Ctx, site: Option<bowshock_model::Location>) -> Option<bowshock_model::Location> {
        site.filter(|s| ctx.terrain && Self::maps_available(ctx) && terrain::covers(*s))
    }

    /// The terrain the 3D replay draws: its site's, when terrain is on and has arrived.
    pub fn replay_terrain(&self, ctx: &Ctx) -> Option<Arc<bowshock_sim::terrain::Terrain>> {
        Self::terrain_site(ctx, self.site()).and_then(|s| self.terrains.of(s))
    }

    /// Starts fetching, on worker threads a few at a time, the satellite tiles the Map view or 3D replay lacks and the elevation
    /// tiles of every flight's site, and builds the terrain of each site whose tiles are all in. Needs a site with a location.
    pub(super) fn fetch_maps(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        let on = ctx.satellite_imagery && Self::maps_available(ctx);
        self.imagery.set_site(self.site().filter(|_| on));
        // Until the map reports the region it shows, the region its first frame shows in a typical centre pane.
        let map = (self.view == CentreView::Map)
            .then(|| self.imagery.map_region().unwrap_or_else(|| ground_track::initial_region(&self.shown.ground, iced::Size::new(900.0, 600.0))));
        let ground = (self.view == CentreView::ThreeD).then(|| {
            let (w, s, e, n) = self.shown.ground.extent();
            w.abs().max(s.abs()).max(e.abs()).max(n.abs())
        });
        // The 3D ground is sharpest at the farthest landing shown.
        let focus = (self.view == CentreView::ThreeD)
            .then(|| {
                self.shown.ground.tracks.iter().filter_map(|t| t.landing()).map(|l| (l.east, l.north)).max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
            })
            .flatten();
        self.imagery.set_focus(focus);
        let serial = self.imagery.serial();
        let (cache, network) = (ctx.env.imagery_cache.clone(), ctx.env.fetch_imagery);
        let mut tasks: Vec<Task<Action<Message>>> = self
            .imagery
            .request(map, ground, self.terrains.in_flight())
            .into_iter()
            .map(|key| {
                let cache = cache.clone();
                bowshock_app_core::worker::perform(
                    move || imagery::fetch(key, cache.as_deref(), network),
                    move |outcome| Action::Own(Message::Imagery(serial, key, outcome)),
                )
            })
            .collect();
        // Every flight's site, the map's first.
        let mut sites: Vec<bowshock_model::Location> = Vec::new();
        for site in self.site().into_iter().chain(self.flights.iter().filter_map(|f| f.spec.location)) {
            if let Some(site) = Self::terrain_site(ctx, Some(site)).filter(|s| !sites.contains(s)) {
                sites.push(site);
            }
        }
        for (site, key) in self.terrains.request(&sites, self.imagery.in_flight()) {
            let cache = cache.clone();
            tasks.push(bowshock_app_core::worker::perform(
                move || terrain::fetch(key, cache.as_deref(), network),
                move |outcome| Action::Own(Message::Terrain(site, key, outcome)),
            ));
        }
        for (site, location, tiles) in self.terrains.ready_to_build() {
            tasks.push(bowshock_app_core::worker::perform(
                move || terrain::build(location, &tiles),
                move |built| Action::Own(Message::TerrainBuilt(site, built.map(Arc::new))),
            ));
        }
        Task::batch(tasks)
    }

    /// The satellite imagery's credit, `terrain` (the terrain's credit or how it is doing) and how the imagery's loading is going,
    /// one per line, for the views they lie under.
    pub fn imagery_note(&self, terrain: Option<String>) -> Option<String> {
        let lines: Vec<String> = [self.imagery.credit(), terrain, self.imagery.status()].into_iter().flatten().collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The 3D replay's line on its terrain: the credit when it draws the site's terrain, else how loading it is going; `None`
    /// with terrain off or no location.
    pub fn terrain_line(&self, ctx: &Ctx) -> Option<String> {
        let site = Self::terrain_site(ctx, self.site())?;
        match self.terrains.of(site) {
            Some(_) => Some(imagery::Source::Terrarium.credit().to_string()),
            None => self.terrains.status(site),
        }
    }
}
