// The flow viewer's GPU pipelines nest deeply enough to need a higher limit (as the app and app-core do).
#![recursion_limit = "256"]

pub mod analyze;
