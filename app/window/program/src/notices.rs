//! The notices of other people's work that the exe is built from, carried inside it: their licences ask for that
//! wherever the program goes. Nothing shows them.

pub const CARRIED: &[&str] = &[
    // the font the kit carries
    include_str!("../../kit/fonts/OFL.txt"),
    // every crate, GPUI and its Apache-2.0 text among them; `.github/crates.py check` keeps it current
    include_str!("../../licences/Rust-crates.txt"),
];
