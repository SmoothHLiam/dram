//! C ABI over dram-core for the browser. web/index.html is the other half.
use dram_core::{Console, H, SAMPLES_PER_TICK, W};
use std::cell::RefCell;
use std::ffi::{c_char, CString};

struct Web {
    con: Option<Console>,
    error: CString,
    rgb: Vec<u32>,
    rgba: Vec<u8>,
    audio: [f32; SAMPLES_PER_TICK],
}

thread_local! {
    static WEB: RefCell<Web> = RefCell::new(Web {
        con: None,
        error: CString::default(),
        rgb: vec![0; W * H],
        rgba: vec![255; W * H * 4],
        audio: [0.0; SAMPLES_PER_TICK],
    });
}

fn main() {}

/// Load a cart from UTF-8 text. Returns 1 if it runs, 0 if the cart was rejected (see dram_error).
///
/// # Safety
/// `text` must point at `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn dram_load(text: *const u8, len: usize) -> i32 {
    let bytes = std::slice::from_raw_parts(text, len);
    let loaded = std::str::from_utf8(bytes).map_err(|e| e.to_string()).and_then(Console::load);
    WEB.with_borrow_mut(|w| {
        let message = loaded.as_ref().err().cloned().unwrap_or_default();
        w.error = CString::new(message.replace('\0', "")).unwrap_or_default();
        w.con = loaded.ok();
        w.con.is_some() as i32
    })
}

/// Advance one frame with a mask of dram_core button bits.
#[no_mangle]
pub extern "C" fn dram_tick(buttons: u32) {
    WEB.with_borrow_mut(|w| {
        if let Some(con) = &mut w.con {
            con.tick(buttons as u8);
            con.audio(&mut w.audio);
        }
    })
}

/// The screen as 160 * 144 RGBA bytes.
#[no_mangle]
pub extern "C" fn dram_frame() -> *const u8 {
    WEB.with_borrow_mut(|w| {
        let Web { con, rgb, rgba, .. } = w;
        if let Some(con) = con {
            con.frame(rgb);
            for (px, c) in rgba.chunks_exact_mut(4).zip(rgb.iter()) {
                px[..3].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
            }
        }
        rgba.as_ptr()
    })
}

/// The 735 mono samples (44.1 kHz) produced by the last dram_tick.
#[no_mangle]
pub extern "C" fn dram_audio() -> *const f32 {
    WEB.with_borrow(|w| w.audio.as_ptr())
}

/// The cart error from dram_load, or the script error that stopped the game. Empty if neither.
#[no_mangle]
pub extern "C" fn dram_error() -> *const c_char {
    WEB.with_borrow_mut(|w| {
        if let Some(e) = w.con.as_ref().and_then(|c| c.error()) {
            w.error = CString::new(e.replace('\0', "")).unwrap_or_default();
        }
        w.error.as_ptr()
    })
}
