//! The engine's calls against made-up PCs and a pretend GitHub on this PC. Nothing here opens a window or touches a
//! real game folder. Tests that install need a pack, see ../../../shell/tests/common/mod.rs.
mod answers;
mod change;
#[path = "../../../shell/tests/common/mod.rs"]
mod common;
mod desk;
mod flows;
mod keep;
#[cfg(unix)]
mod laid;
#[cfg(unix)]
mod left;
mod mods;
mod news;
mod pc;
mod pictures;
mod read;
#[cfg(unix)]
mod restart;
mod shown;
mod update;
