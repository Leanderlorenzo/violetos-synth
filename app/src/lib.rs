//! Synth: the instrument of the web page in `../synth`, running on the phone.
//!
//! One thread owns `Looper` and `Engine` (audio.rs); it takes `Input`s and renders sound.
//! The other draws the `View` it publishes and turns fingers into `Input`s (ui, main.rs).
pub mod heap;
pub mod types;
pub mod voice;
pub mod engine;
pub mod looper;
pub mod store;
pub mod audio;
pub mod ui;
