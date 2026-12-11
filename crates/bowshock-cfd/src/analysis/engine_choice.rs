//! Which engine solves the conditions of an [`Analysis`].

#[cfg(doc)]
use super::{Analysis, AnalysisSpec, Condition};

/// Which engine solves a [`Condition`]; chosen with [`Analysis::engine`]. Hidden.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Engine {
    /// The axisymmetric drag solver at zero incidence, the sting-grid 3D Euler solver at an angle of attack.
    Legacy,
    /// The 3D solver on the base-wake grid for every condition: wedge at zero incidence, sector with fins, half domain at an angle of attack.
    Solver3,
}

impl Default for Engine {
    fn default() -> Engine {
        Engine::DEFAULT
    }
}

impl Engine {
    /// The engine a new [`Analysis`] uses unless `BOWSHOCK_ENGINE` says otherwise (see [`Engine::from_env`]) and an [`AnalysisSpec`] without an `engine` key means.
    pub const DEFAULT: Engine = Engine::Solver3;

    /// Why [`Engine::from_env`] chose [`Engine::Legacy`] on its own: the default engine needs a GPU and this machine has none.
    /// `None` when `BOWSHOCK_ENGINE` names an engine or the default engine runs as it is.
    pub fn no_gpu_fallback() -> Option<&'static str> {
        let named = std::env::var("BOWSHOCK_ENGINE").is_ok_and(|v| {
            let v = v.trim();
            v.eq_ignore_ascii_case("3d") || v.eq_ignore_ascii_case("solver3") || v.eq_ignore_ascii_case("legacy")
        });
        (!named && Engine::DEFAULT == Engine::Solver3 && crate::device::gpu_name().is_none())
            .then_some("No GPU was found, so the faster legacy engine (axisymmetric drag, 3D Euler stability) was used instead of the 3D CFD solver; its drag and stability are less accurate. Set BOWSHOCK_ENGINE=3d to run the 3D solver on the CPU or on a remote GPU.")
    }

    /// The engine `BOWSHOCK_ENGINE` names (`3d` or `solver3`, `legacy`); unset or anything else: [`Engine::DEFAULT`], or [`Engine::Legacy`] without a GPU
    /// ([`Engine::no_gpu_fallback`]). The default of every new [`Analysis`].
    pub fn from_env() -> Engine {
        match std::env::var("BOWSHOCK_ENGINE").as_deref().map(str::trim) {
            Ok(v) if v.eq_ignore_ascii_case("3d") || v.eq_ignore_ascii_case("solver3") => Engine::Solver3,
            Ok(v) if v.eq_ignore_ascii_case("legacy") => Engine::Legacy,
            _ if Engine::no_gpu_fallback().is_some() => Engine::Legacy,
            _ => Engine::DEFAULT,
        }
    }
}
