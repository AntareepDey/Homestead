#![recursion_limit = "512"]
pub mod sim;
pub mod weather;
pub mod wash;
pub mod env;
pub mod mesh;
pub mod porsche;
pub mod soil;
pub mod workshop;
pub mod garden;
pub mod economy;
pub mod life;
pub mod story;
pub mod game;
pub mod props;
#[cfg(target_arch = "wasm32")]
mod render;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(all(target_arch = "wasm32", feature = "threads"))]
pub use wasm_bindgen_rayon::init_thread_pool;
