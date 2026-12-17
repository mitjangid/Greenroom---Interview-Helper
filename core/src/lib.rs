//! Core logic for GreenRoom - Interview Rehearse App. No UI and no network code lives here.

pub mod config;
pub mod logging;
pub mod paths;

pub use config::Config;
pub use logging::{redact, Logger};
pub use paths::AppPaths;
