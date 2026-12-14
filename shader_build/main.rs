#[cfg(feature = "game")]
include!("build.rs");

#[cfg(not(feature = "game"))]
fn main() {}
