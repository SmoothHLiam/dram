use dram_core::{Console, A, B, DOWN, H, LEFT, RIGHT, SAMPLES_PER_TICK, SAMPLE_RATE, UP, W};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const USAGE: &str = "usage:
  dram run <cart>                        play in a window (arrows, Z = A, X = B, P pauses, Esc quits)
  dram check <cart>                      validate the cart and report its size
  dram shot <cart> [--frames N] [--input SCRIPT] [-o out.png]
                                         run N frames headless (default 60) and save the screen
                                         SCRIPT holds buttons from a frame on: 30:a,32:-,60:ra
                                         (l r u d a b, - for none)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run", cart] => load(cart).and_then(run),
        ["check", cart] => load(cart).and_then(|c| done(&c)),
        ["shot", cart, ref opts @ ..] => shot(cart, opts),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn load(path: &str) -> Result<Console, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let con = Console::load(&text).map_err(|e| format!("{path}: {e}"))?;
    println!("{} by {} ({}), {} of 65536 bytes", con.cart.title, con.cart.author, con.cart.model, text.len());
    Ok(con)
}

/// A script error is a failure for `check` and `shot`, so an agent sees it in the exit code.
fn done(con: &Console) -> Result<(), String> {
    con.error().map_or(Ok(()), |e| Err(format!("script error: {e}")))
}

fn shot(path: &str, opts: &[&str]) -> Result<(), String> {
    let (mut frames, mut out) = (60u32, "shot.png");
    let mut script: Vec<(u32, u8)> = Vec::new();
    for pair in opts.chunks(2) {
        match pair {
            ["--frames", n] => frames = n.parse().map_err(|_| format!("--frames: `{n}` is not a number"))?,
            ["-o", p] => out = p,
            ["--input", s] => {
                for step in s.split(',') {
                    let bad = || format!("--input: `{step}` is not FRAME:BUTTONS, e.g. 30:a or 60:-");
                    let (at, held) = step.split_once(':').ok_or_else(bad)?;
                    let mut mask = 0;
                    for c in held.chars().filter(|c| *c != '-') {
                        mask |= [LEFT, RIGHT, UP, DOWN, A, B]["lrudab".find(c).ok_or_else(bad)?];
                    }
                    script.push((at.parse().map_err(|_| bad())?, mask));
                }
            }
            _ => return Err(USAGE.into()),
        }
    }
    let mut con = load(path)?;
    for f in 0..frames {
        con.tick(script.iter().rev().find(|(at, _)| *at <= f).map_or(0, |s| s.1));
    }
    let mut rgb = vec![0u32; W * H];
    con.frame(&mut rgb);
    // 4x so the image is easy to look at
    const S: usize = 4;
    let mut bytes = Vec::with_capacity(W * H * S * S * 3);
    for y in 0..H * S {
        for x in 0..W * S {
            let c = rgb[y / S * W + x / S];
            bytes.extend([(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
    }
    let file = std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), (W * S) as u32, (H * S) as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().and_then(|mut w| w.write_image_data(&bytes)).map_err(|e| format!("{out}: {e}"))?;
    println!("wrote {out} after {frames} frames");
    done(&con)
}

fn run(mut con: Console) -> Result<(), String> {
    use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};
    let opts = WindowOptions { scale: Scale::X4, ..WindowOptions::default() };
    let mut window = Window::new(&format!("Dram - {}", con.cart.title), W, H, opts).map_err(|e| e.to_string())?;
    // shortcut: minifb's limiter is the 60 Hz clock, upgrade to a fixed-step accumulator if timing drifts
    window.set_target_fps(60);

    let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
    let _stream = audio(queue.clone()).map_err(|e| eprintln!("no sound: {e}")).ok();

    let keys = [(Key::Left, LEFT), (Key::Right, RIGHT), (Key::Up, UP), (Key::Down, DOWN), (Key::Z, A), (Key::X, B)];
    let mut rgb = vec![0u32; W * H];
    let mut samples = [0f32; SAMPLES_PER_TICK];
    let mut paused = false;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        // Pause belongs to the console, so no cart has to implement it.
        paused ^= window.is_key_pressed(Key::P, KeyRepeat::No);
        if paused {
            window.update();
            continue;
        }
        let buttons = keys.iter().filter(|(k, _)| window.is_key_down(*k)).fold(0, |m, (_, b)| m | b);
        con.tick(buttons);
        con.audio(&mut samples);
        {
            let mut q = queue.lock().unwrap();
            q.extend(samples);
            // keep latency under 0.1 s if the window runs faster than the sound card
            let extra = q.len().saturating_sub(SAMPLE_RATE as usize / 10);
            q.drain(..extra);
        }
        con.frame(&mut rgb);
        window.update_with_buffer(&rgb, W, H).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn audio(queue: Arc<Mutex<VecDeque<f32>>>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host().default_output_device().ok_or("no output device")?;
    // shortcut: asks the device for 44.1 kHz stereo, add resampling if a device refuses it
    let config = cpal::StreamConfig { channels: 2, sample_rate: SAMPLE_RATE, buffer_size: cpal::BufferSize::Default };
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut q = queue.lock().unwrap();
                for pair in out.chunks_mut(2) {
                    pair.fill(q.pop_front().unwrap_or(0.0));
                }
            },
            |e| eprintln!("sound: {e}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
