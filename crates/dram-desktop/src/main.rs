use dram_core::{Cart, Console, A, B, DOWN, H, LEFT, RIGHT, SAMPLES_PER_TICK, SAMPLE_RATE, UP, W};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const USAGE: &str = "usage:
  dram                show a menu of the carts in the `carts` folder beside the program
  dram run <cart>     play in a window (arrows, Z or Enter = A, X = B, P pauses, Esc quits;
                      or a gamepad: D-pad or left stick, A, B, Start pauses, Select quits)
  dram check <cart>   validate the cart, run 60 frames, report its size and describe each sound
  dram shot <cart> [--frames N] [--input SCRIPT] [--bot FILE] [--at N,N] [--wav FILE] [-o out.png]
                      run N frames headless (default 60), save the screen, print trace() lines
    --input SCRIPT    hold buttons from a frame on: 30:a,32:-,60:ra (l r u d a b, - for none)
    --bot FILE        Lua run inside the cart; its bot(frame) returns the buttons to hold
    --at N,N          also save out-N.png after N frames
    --wav FILE        save the sound of the run";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => menu(),
        ["run", cart] => load(cart).and_then(|c| run(c, false)).map(|_| ()),
        ["check", cart] => load(cart).and_then(check),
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

fn check(mut con: Console) -> Result<(), String> {
    for _ in 0..60 {
        con.tick(0);
    }
    // Nobody can hear a headless run, so say what each sound is in numbers.
    for (i, s) in con.render_sounds().iter().enumerate() {
        let window = (SAMPLE_RATE as usize / 20).min(s.len()); // 50 ms
        if window < 2 {
            println!("sound {i}: silent");
            continue;
        }
        // pitch from zero crossings: rough, and meaningless for noise
        let hz = |part: &[f32]| {
            let crossings = part.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
            crossings as f32 / 2.0 * SAMPLE_RATE as f32 / part.len() as f32
        };
        let pitch = if con.cart.sounds[i][0] == 3.0 {
            "noise".to_string()
        } else {
            format!("about {:.0} Hz at the start, {:.0} Hz at the end", hz(&s[..window]), hz(&s[s.len() - window..]))
        };
        let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!("sound {i}: {:.2} s, peak {peak:.2}, {pitch}", s.len() as f32 / SAMPLE_RATE as f32);
    }
    done(&con)
}

fn mask(held: &str) -> Option<u8> {
    held.chars().filter(|c| *c != '-').try_fold(0, |m, c| Some(m | [LEFT, RIGHT, UP, DOWN, A, B]["lrudab".find(c)?]))
}

fn shot(path: &str, opts: &[&str]) -> Result<(), String> {
    let (mut frames, mut out) = (60u32, "shot.png");
    let (mut at, mut wav, mut bot) = (Vec::<u32>::new(), None, None);
    let mut script: Vec<(u32, u8)> = Vec::new();
    for pair in opts.chunks(2) {
        match pair {
            ["--frames", n] => frames = n.parse().map_err(|_| format!("--frames: `{n}` is not a number"))?,
            ["-o", p] => out = p,
            ["--wav", p] => wav = Some(*p),
            ["--bot", p] => bot = Some(std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?),
            ["--at", s] => {
                for n in s.split(',') {
                    at.push(n.parse().map_err(|_| format!("--at: `{n}` is not a frame number"))?);
                }
            }
            ["--input", s] => {
                for step in s.split(',') {
                    let bad = || format!("--input: `{step}` is not FRAME:BUTTONS, e.g. 30:a or 60:-");
                    let (at, held) = step.split_once(':').ok_or_else(bad)?;
                    script.push((at.parse().map_err(|_| bad())?, mask(held).ok_or_else(bad)?));
                }
            }
            _ => return Err(USAGE.into()),
        }
    }
    let mut con = load(path)?;
    if let Some(code) = &bot {
        con.exec(code, "bot");
    }
    for line in con.traces() {
        println!("trace init: {line}");
    }
    let mut sound = Vec::new();
    let mut samples = [0f32; SAMPLES_PER_TICK];
    for f in 0..frames {
        let scripted = script.iter().rev().find(|(at, _)| *at <= f).map_or(0, |s| s.1);
        // the bot wins when it answers; when it returns nil the --input script applies
        let held = match bot.as_ref().and_then(|_| con.bot(f)) {
            Some(s) => mask(&s).ok_or(format!("bot returned `{s}`; use letters from l r u d a b"))?,
            None => scripted,
        };
        con.tick(held);
        for line in con.traces() {
            println!("trace {f}: {line}");
        }
        if wav.is_some() {
            con.audio(&mut samples);
            sound.extend(samples);
        }
        if let Some(e) = con.error() {
            println!("script error on frame {f}: {e}");
            break;
        }
        if at.contains(&(f + 1)) {
            save(&con, &format!("{}-{}.png", out.trim_end_matches(".png"), f + 1))?;
        }
    }
    save(&con, out)?;
    if let Some(p) = wav {
        // 16-bit mono WAV
        let data: Vec<u8> = sound.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect();
        let mut b = Vec::from(*b"RIFF");
        b.extend((36 + data.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        b.extend(SAMPLE_RATE.to_le_bytes());
        b.extend((SAMPLE_RATE * 2).to_le_bytes());
        b.extend(b"\x02\0\x10\0data");
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        std::fs::write(p, b).map_err(|e| format!("{p}: {e}"))?;
        println!("wrote {p}");
    }
    let counts: Vec<String> = con.sfx_counts().iter().enumerate().map(|(i, n)| format!("{i} x{n}")).collect();
    println!("sounds played: {}", if counts.is_empty() { "the cart has none".into() } else { counts.join(", ") });
    done(&con)
}

fn save(con: &Console, out: &str) -> Result<(), String> {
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
    println!("wrote {out}");
    Ok(())
}

// The menu is itself a cart: it draws the list and reports the choice with trace().
const MENU: &str = "local sel = 1
function update()
  if btnp(2) then sel = (sel - 2) % #names + 1 end
  if btnp(3) then sel = sel % #names + 1 end
  if btnp(4) then trace(sel) end
end
function draw()
  cls(1)
  text('DRAM', 64, 6, 8, 2)
  local top = math.max(0, sel - 12)
  for i = top + 1, math.min(#names, top + 12) do
    local y = 16 + (i - top) * 9
    if i == sel then rect(8, y - 2, 144, 9, 12, true) end
    text(names[i], 12, y, 4)
  end
  text('A PLAY  START PAUSE  SELECT BACK', 16, 136, 3)
end";

fn menu() -> Result<(), String> {
    let dir = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("carts");
    let mut carts: Vec<(String, String)> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}\n\n{USAGE}", dir.display()))?
        .filter_map(|f| std::fs::read_to_string(f.ok()?.path()).ok())
        .filter_map(|text| Some((Cart::parse(&text).ok()?.title, text)))
        .collect();
    carts.sort();
    if carts.is_empty() {
        return Err(format!("no carts in {}\n\n{USAGE}", dir.display()));
    }
    // {:?} writes the titles as quoted strings that Lua reads too
    let names: Vec<String> = carts.iter().map(|c| format!("{:?}", c.0)).collect();
    let picker = format!(
        "dram 1\ntitle: Menu\nauthor: dram\nmodel: none\n--- prompt\n--- sprites\n--- sounds\n--- code\nnames = {{{}}}\n{MENU}",
        names.join(",")
    );
    loop {
        let End::Pick(i) = run(Console::load(&picker)?, true)? else { return Ok(()) };
        if let End::Closed = run(Console::load(&carts[i].1)?, false)? {
            return Ok(());
        }
    }
}

enum End {
    Closed,
    Back,
    Pick(usize),
}

/// Play until the window closes, the player backs out (Esc or Select), or, for the menu, a cart is picked.
fn run(mut con: Console, menu: bool) -> Result<End, String> {
    use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};
    let opts = WindowOptions { scale: Scale::X4, ..WindowOptions::default() };
    let mut window = Window::new(&format!("Dram - {}", con.cart.title), W, H, opts).map_err(|e| e.to_string())?;
    // shortcut: minifb's limiter is the 60 Hz clock, upgrade to a fixed-step accumulator if timing drifts
    window.set_target_fps(60);

    let queue = Arc::new(Mutex::new(VecDeque::<f32>::new()));
    let _stream = audio(queue.clone()).map_err(|e| eprintln!("no sound: {e}")).ok();

    let keys = [(Key::Left, LEFT), (Key::Right, RIGHT), (Key::Up, UP), (Key::Down, DOWN), (Key::Z, A), (Key::X, B),
        // Steam's desktop layout sends Enter for the A button
        (Key::Enter, A), (Key::Space, A)];
    let mut rgb = vec![0u32; W * H];
    let mut samples = [0f32; SAMPLES_PER_TICK];
    let mut pads = gilrs::Gilrs::new().map_err(|e| eprintln!("no gamepad: {e}")).ok();
    for (_, p) in pads.iter().flat_map(|g| g.gamepads()) {
        eprintln!("gamepad: {}", p.name());
    }
    let (mut paused, mut start_was, mut armed) = (false, false, false);
    while window.is_open() {
        let (mut pad, mut start, mut back) = pads.as_mut().map_or((0, false, false), gamepad);
        pad = keys.iter().filter(|(k, _)| window.is_key_down(*k)).fold(pad, |m, (_, b)| m | b);
        back |= window.is_key_down(Key::Escape);
        // Whatever was held when this screen opened (the A that picked the cart, the Select
        // that left it) is ignored until it is let go.
        armed |= pad == 0 && !start && !back;
        if !armed {
            (pad, start, back) = (0, false, false);
        }
        if back {
            return Ok(End::Back);
        }
        // Pause belongs to the console, so no cart has to implement it.
        paused ^= window.is_key_pressed(Key::P, KeyRepeat::No) || (start && !start_was);
        start_was = start;
        if paused {
            window.update();
            continue;
        }
        con.tick(pad);
        for line in con.traces() {
            match line.parse::<usize>() {
                Ok(n) if menu => return Ok(End::Pick(n - 1)),
                _ => eprintln!("trace: {line}"),
            }
        }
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
    Ok(End::Closed)
}

/// Buttons held on any connected gamepad, and whether Start and Select are down.
fn gamepad(pads: &mut gilrs::Gilrs) -> (u8, bool, bool) {
    use gilrs::{Axis, Button};
    while pads.next_event().is_some() {} // gilrs only updates its state as events are read
    let (mut held, mut start, mut back) = (0, false, false);
    for (_, p) in pads.gamepads() {
        let (x, y) = (p.value(Axis::LeftStickX), p.value(Axis::LeftStickY));
        let map = [
            (p.is_pressed(Button::DPadLeft) || x < -0.5, LEFT),
            (p.is_pressed(Button::DPadRight) || x > 0.5, RIGHT),
            (p.is_pressed(Button::DPadUp) || y > 0.5, UP),
            (p.is_pressed(Button::DPadDown) || y < -0.5, DOWN),
            (p.is_pressed(Button::South), A),
            (p.is_pressed(Button::East), B),
        ];
        held |= map.iter().filter(|m| m.0).fold(0, |m, b| m | b.1);
        start |= p.is_pressed(Button::Start);
        back |= p.is_pressed(Button::Select);
    }
    (held, start, back)
}

fn audio(queue: Arc<Mutex<VecDeque<f32>>>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host().default_output_device().ok_or("no output device")?;
    // Play at whatever rate and channel count the device already uses.
    // shortcut: f32 output and sample-and-hold resampling, upgrade if a device wants i16 or it sounds rough
    let default = device.default_output_config().map_err(|e| e.to_string())?;
    let (rate, channels) = (default.sample_rate(), default.channels());
    let config = cpal::StreamConfig { channels, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
    let step = SAMPLE_RATE as f32 / rate as f32;
    let (mut pos, mut cur) = (1.0f32, 0.0f32);
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut q = queue.lock().unwrap();
                for frame in out.chunks_mut(channels as usize) {
                    pos += step;
                    while pos >= 1.0 {
                        cur = q.pop_front().unwrap_or(0.0);
                        pos -= 1.0;
                    }
                    frame.fill(cur);
                }
            },
            |e| eprintln!("sound: {e}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
