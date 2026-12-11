//! The `CFD table` method: the bridge from the document to `bowshock-cfd`'s solver, its off-thread solve, the staleness hashes of stored tables and their
//! interpolation onto the plots' Mach grid. One job is the drag nodes plus (unless left out) the 3D stability nodes ([`lift_nodes`]) and gives one [`CfdTable`](bowshock_model::CfdTable).

mod fields;
mod fresh;
mod remote;
mod run;
mod share;
#[cfg(test)]
mod tests;

pub use fields::*;
pub use fresh::*;
pub use run::*;

/// The example rocket's plan, for the tests of the modules that play scripted solves.
#[cfg(test)]
pub(in crate::analyze) fn test_plan() -> bowshock_app_core::cfd_plan::Plan {
    let (rocket, vehicle) = tests::example();
    bowshock_app_core::cfd_plan::plan(&rocket, &vehicle, bowshock_ui::units::UnitSystem::default()).expect("the example is an axisymmetric stack")
}
