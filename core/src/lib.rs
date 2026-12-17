//! Core logic for GreenRoom - Interview Rehearse App.
//! Config, portable paths, logging, encrypted secrets, prompt templates,
//! token trimming, the AI gateway, encrypted history database, sessions,
//! exports, hotkeys, question bank, mock interview engine, and STAR stories.

pub mod coding;
pub mod config;
pub mod db;
pub mod export;
pub mod gateway;
pub mod hex;
pub mod hotkeys;
pub mod language;
pub mod logging;
pub mod mock_interview;
pub mod net;
pub mod paths;
pub mod prep;
pub mod question_bank;
pub mod question_seeds;
pub mod review;
pub mod screen;
pub mod secrets;
pub mod session;
pub mod speech;
pub mod star;
pub mod templates;
pub mod theme;
pub mod tokens;
pub mod voice;

pub use config::Config;
pub use db::{Database, DbError};
pub use logging::{redact, Logger};
pub use paths::AppPaths;
