//! Dram's headless core: no window, audio device or clock. See SPEC.md.
pub mod cart;
mod console;
mod sfxr;
pub use cart::Cart;
pub use console::*;
