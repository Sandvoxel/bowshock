//! The state of the open rocket every screen shares: document, physics, selection, settings, checks, analysis compute and the
//! `Request`/`Action` a screen hands the router. Knows no screens.

// wgpu-core's auto-trait chain (the render pipeline: Sync -> ... -> Hub: Send) exceeds the default depth on current nightly.
#![recursion_limit = "256"]

pub mod aero;
pub mod bundle;
#[cfg(feature = "cfd")]
pub mod cfd_interp;
#[cfg(feature = "cfd")]
pub mod cfd_plan;
#[cfg(feature = "cfd")]
pub mod cfd_remote;
#[cfg(feature = "cfd")]
pub mod cfd_wording;
pub mod checks;
pub mod clipboard;
pub mod ctx;
pub mod cutouts;
pub mod diagnostics;
pub mod dialogs;
pub mod document;
pub mod drill;
pub mod edit_log;
pub mod env;
pub mod envelope;
pub mod examples;
pub mod files_name;
pub mod flash;
pub mod flight;
pub mod flutter;
pub mod glitchtip;
pub mod health;
pub mod history;
pub mod library;
pub mod live;
pub mod menu;
pub mod open;
pub mod ork_export;
pub mod overlay;
pub mod physics;
pub mod recent;
pub mod recovery;
pub mod refs;
pub mod render;
pub mod request;
pub mod run_report;
pub mod selection_set;
pub mod settings;
pub mod symmetry;
pub mod thumbnail;
pub mod uncertainty;
pub mod update;
pub mod user_sites;
pub mod worker;

pub use ctx::{Ctx, Mode, Selection};
pub use request::{Action, Request, WindowRequest};
pub use run_report::{RunLine, RunReport, RunSummary};
