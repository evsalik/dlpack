//! The Deadlock Pack installer's logic, ported from Install.ps1. It reads the pack and the PC, works out what an
//! install would write (`plan`) and does it (`install`). Only `install` writes to a game or Steam folder.
//! Line numbers in comments (L123) are lines of Install.ps1 6.5.0-beta.4; in `install` and `download`, of
//! 6.5.0-beta.6.
pub mod addons;
pub mod autoexec;
pub mod context;
pub mod download;
pub mod env;
pub mod exact;
pub mod gameinfo;
pub mod install;
pub mod maps;
pub mod model;
pub mod own;
pub mod plan;
pub mod ps;
pub mod quality;
pub mod side;
pub mod state;
pub mod valve;
pub mod variants;
pub mod video;
pub mod vpk;
