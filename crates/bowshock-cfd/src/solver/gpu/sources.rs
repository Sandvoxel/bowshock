// The solver sources every precision module includes, in dependency order.

include!("common.rs");
include!("axisymmetric/body.rs");
include!("three_d/body.rs");
include!("implicit_common.rs");
include!("three_d/viscous.rs");
include!("three_d/turbulence.rs");
include!("three_d/rans.rs");
include!("three_d/implicit.rs");
include!("three_d/stages.rs");
include!("three_d/memory.rs");
include!("axisymmetric/implicit.rs");
include!("axisymmetric/viscous.rs");
include!("axisymmetric/turbulence.rs");
include!("control.rs");
