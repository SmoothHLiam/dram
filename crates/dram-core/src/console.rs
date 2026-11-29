use crate::cart::{Cart, TRANSPARENT};
use crate::sfxr::Synth;
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, VmState};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub const W: usize = 160;
pub const H: usize = 144;
pub const SAMPLE_RATE: u32 = 44_100;
/// Audio samples a frontend should pull after each tick.
pub const SAMPLES_PER_TICK: usize = SAMPLE_RATE as usize / 60;
pub const CPU_PER_FRAME: u32 = 2_000_000;
pub const MEMORY_BYTES: usize = 16 << 20;
pub const PALETTE: [u32; 16] = [
    0x0b0b12, 0x2b2d42, 0x5c5f77, 0xa9adc1, 0xf4f4f4, 0x7a2e3b, 0xd1344b, 0xf08a3c,
    0xf6d357, 0x8a5a3c, 0x2e7d4f, 0x6cc24a, 0x1f4e9c, 0x3fa7e0, 0x7b4bb3, 0xf29ac0,
];

/// Button bits for `Console::tick`.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;
pub const A: u8 = 16;
pub const B: u8 = 32;

// 3x5 glyphs for ASCII 32..=96, one octal digit per row, top row first.
#[rustfmt::skip]
const FONT: [u16; 65] = [
    0o00000, 0o22202, 0o55000, 0o57575, 0o36236, 0o51245, 0o25253, 0o22000, // space ! " # $ % & '
    0o12221, 0o42224, 0o52725, 0o02720, 0o00024, 0o00700, 0o00002, 0o11244, // ( ) * + , - . /
    0o75557, 0o26227, 0o61247, 0o61216, 0o55711, 0o74616, 0o34757, 0o71222, // 0-7
    0o75757, 0o75716, 0o02020, 0o02024, 0o12421, 0o07070, 0o42124, 0o61202, // 8 9 : ; < = > ?
    0o25743, 0o25755, 0o65656, 0o34443, 0o65556, 0o74647, 0o74644, 0o34553, // @ A-G
    0o55755, 0o72227, 0o11152, 0o55655, 0o44447, 0o57555, 0o65555, 0o25552, // H-O
    0o65644, 0o25563, 0o65655, 0o34216, 0o72222, 0o55557, 0o55552, 0o55575, // P-W
    0o55255, 0o55222, 0o71247, 0o32223, 0o44211, 0o62226, 0o25000, 0o00007, // X Y Z [ \ ] ^ _
    0o42000,                                                                // `
];
const FONT_BRACES: [u16; 4] = [0o32623, 0o22222, 0o62326, 0o03600]; // { | } ~

fn glyph(c: char) -> u16 {
    match c.to_ascii_uppercase() as u32 {
        n @ 32..=96 => FONT[n as usize - 32],
        n @ 123..=126 => FONT_BRACES[n as usize - 123],
        _ => FONT[('?' as usize) - 32],
    }
}

struct State {
    fb: Vec<u8>,
    sprites: Vec<[u8; 64]>,
    sounds: Vec<[f32; 23]>,
    voices: [Option<Synth>; 4],
    btn: u8,
    prev: u8,
    rng: u64,
    trace: Vec<String>,
    played: Vec<u32>,
}

impl State {
    fn pix(&mut self, x: i32, y: i32, c: u8) {
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.fb[y as usize * W + x as usize] = c;
        }
    }

    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y.max(0)..y.saturating_add(w.min(0).max(h)).min(H as i32) {
            for xx in x.max(0)..x.saturating_add(w).min(W as i32) {
                self.fb[yy as usize * W + xx as usize] = c;
            }
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u8) {
        // Clamp so a wild coordinate cannot spin here outside the Lua CPU budget.
        let [mut x0, mut y0, x1, y1] = [x0, y0, x1, y1].map(|v| v.clamp(-1024, 1024));
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
        let mut err = dx + dy;
        loop {
            self.pix(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn text(&mut self, s: &str, x: i32, y: i32, c: u8, k: i32) {
        let (mut cx, mut cy) = (x, y);
        for ch in s.chars() {
            if ch == '\n' {
                (cx, cy) = (x, cy.saturating_add(6 * k));
                continue;
            }
            let g = glyph(ch);
            for i in 0..15 {
                if g >> (14 - i) & 1 == 1 {
                    self.fill(cx.saturating_add(i % 3 * k), cy.saturating_add(i / 3 * k), k, k, c);
                }
            }
            cx = cx.saturating_add(4 * k);
        }
    }

    fn circ(&mut self, x: i32, y: i32, r: i32, c: u8, fill: bool) {
        // Clamped so the loop stays short and the sums cannot overflow.
        let (x, y, r) = (x.clamp(-4096, 4096), y.clamp(-4096, 4096), r.clamp(0, 1024));
        // midpoint circle: walk one octant, mirror it
        let (mut dx, mut dy, mut err) = (r, 0, 1 - r);
        while dx >= dy {
            if fill {
                for (hw, row) in [(dx, dy), (dx, -dy), (dy, dx), (dy, -dx)] {
                    self.fill(x - hw, y + row, 2 * hw + 1, 1, c);
                }
            } else {
                for (px, py) in [(dx, dy), (dy, dx)] {
                    for (sx, sy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                        self.pix(x + px * sx, y + py * sy, c);
                    }
                }
            }
            dy += 1;
            if err < 0 {
                err += 2 * dy + 1;
            } else {
                dx -= 1;
                err += 2 * (dy - dx) + 1;
            }
        }
    }

    fn rnd(&mut self) -> u64 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn int(v: f64) -> i32 {
    v.floor() as i32
}

fn color(c: Option<f64>) -> u8 {
    int(c.unwrap_or(0.0)).rem_euclid(16) as u8
}

// pcall and xpcall go because they could catch the out-of-CPU error and loop forever.
const PRELUDE: &str = "dofile, loadfile, load, print, collectgarbage, pcall, xpcall = nil
math.randomseed = nil
function math.random(a, b)
  if not a then return rnd() elseif not b then return rnd(a) + 1 else return rnd(b - a + 1) + a end
end";

pub struct Console {
    pub cart: Cart,
    lua: Lua,
    st: Rc<RefCell<State>>,
    cpu: Rc<Cell<u32>>,
    error: Option<String>,
    frame: u64,
    seeded: bool,
}

impl Console {
    /// Parse a cart and run its script and `init()`. A cart that fails to parse is an `Err`;
    /// a script error gives a console showing the error screen (see `error`).
    pub fn load(text: &str) -> Result<Console, String> {
        let cart = Cart::parse(text)?;
        let st = Rc::new(RefCell::new(State {
            fb: vec![0; W * H],
            sprites: cart.sprites.clone(),
            sounds: cart.sounds.clone(),
            voices: [None, None, None, None],
            btn: 0,
            prev: 0,
            rng: 0x9E37_79B9_7F4A_7C15,
            trace: Vec::new(),
            played: vec![0; cart.sounds.len()],
        }));
        let cpu = Rc::new(Cell::new(0));
        let lua = Self::vm(&st, &cpu).map_err(|e| e.to_string())?;
        let mut con = Console { cart, lua, st, cpu, error: None, frame: 0, seeded: false };
        // Leading newlines make Lua's line numbers match the cart file.
        let src = format!("{}{}", "\n".repeat(con.cart.code_line - 1), con.cart.code);
        let loaded = con.lua.load(src).set_name("=cart").exec();
        con.check(loaded);
        con.call("init");
        Ok(con)
    }

    fn vm(st: &Rc<RefCell<State>>, cpu: &Rc<Cell<u32>>) -> mlua::Result<Lua> {
        let lua = Lua::new_with(StdLib::MATH | StdLib::STRING | StdLib::TABLE, LuaOptions::default())?;
        lua.set_memory_limit(MEMORY_BYTES)?;
        let budget = cpu.clone();
        lua.set_hook(HookTriggers::new().every_nth_instruction(1000), move |_, _| {
            budget.set(budget.get() + 1000);
            if budget.get() > CPU_PER_FRAME {
                return Err(mlua::Error::runtime(format!(
                    "out of CPU: more than {CPU_PER_FRAME} instructions in one frame"
                )));
            }
            Ok(VmState::Continue)
        })?;

        let g = lua.globals();
        let s = st.clone();
        g.set("cls", lua.create_function(move |_, c: Option<f64>| {
            s.borrow_mut().fb.fill(color(c));
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("pix", lua.create_function(move |_, (x, y, c): (f64, f64, Option<f64>)| {
            s.borrow_mut().pix(int(x), int(y), color(c));
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("line", lua.create_function(move |_, (x0, y0, x1, y1, c): (f64, f64, f64, f64, Option<f64>)| {
            s.borrow_mut().line(int(x0), int(y0), int(x1), int(y1), color(c));
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("rect", lua.create_function(move |_, (x, y, w, h, c, fill): (f64, f64, f64, f64, Option<f64>, Option<bool>)| {
            let (x, y, w, h, c) = (int(x), int(y), int(w), int(h), color(c));
            let mut s = s.borrow_mut();
            if fill == Some(true) {
                s.fill(x, y, w, h, c);
            } else if w > 0 && h > 0 {
                s.fill(x, y, w, 1, c);
                s.fill(x, y.saturating_add(h - 1), w, 1, c);
                s.fill(x, y, 1, h, c);
                s.fill(x.saturating_add(w - 1), y, 1, h, c);
            }
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("spr", lua.create_function(move |_, (n, x, y, fx, fy): (f64, f64, f64, Option<bool>, Option<bool>)| {
            let mut s = s.borrow_mut();
            let Some(&sprite) = s.sprites.get(n.floor() as usize).filter(|_| n >= 0.0) else {
                return Err(mlua::Error::runtime(format!("spr: there is no sprite {n}")));
            };
            for i in 0..64i32 {
                let sx = if fx == Some(true) { 7 - i % 8 } else { i % 8 };
                let sy = if fy == Some(true) { 7 - i / 8 } else { i / 8 };
                let c = sprite[(sy * 8 + sx) as usize];
                if c != TRANSPARENT {
                    s.pix(int(x).saturating_add(i % 8), int(y).saturating_add(i / 8), c);
                }
            }
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("text", lua.create_function(move |_, (t, x, y, c, k): (mlua::LuaString, Option<f64>, Option<f64>, Option<f64>, Option<f64>)| {
            let c = if c.is_none() { 4 } else { color(c) };
            let k = int(k.unwrap_or(1.0)).clamp(1, 8);
            s.borrow_mut().text(&t.to_string_lossy(), int(x.unwrap_or(0.0)), int(y.unwrap_or(0.0)), c, k);
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("circ", lua.create_function(move |_, (x, y, r, c, fill): (f64, f64, f64, Option<f64>, Option<bool>)| {
            s.borrow_mut().circ(int(x), int(y), int(r), color(c), fill == Some(true));
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("trace", lua.create_function(move |_, args: mlua::Variadic<mlua::Value>| {
            let mut s = s.borrow_mut();
            // capped so a frontend that never reads traces cannot fill memory
            if s.trace.len() < 1000 {
                let line: Vec<String> = args.iter().map(|v| v.to_string().unwrap_or_default()).collect();
                s.trace.push(line.join(" "));
            }
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("btn", lua.create_function(move |_, b: f64| {
            Ok((0.0..6.0).contains(&b) && s.borrow().btn >> b as u8 & 1 == 1)
        })?)?;
        let s = st.clone();
        g.set("btnp", lua.create_function(move |_, b: f64| {
            let s = s.borrow();
            Ok((0.0..6.0).contains(&b) && (s.btn & !s.prev) >> b as u8 & 1 == 1)
        })?)?;
        let s = st.clone();
        g.set("sfx", lua.create_function(move |_, (n, ch): (f64, Option<f64>)| {
            let mut s = s.borrow_mut();
            let Some(&params) = s.sounds.get(n.floor() as usize).filter(|_| n >= 0.0) else {
                return Err(mlua::Error::runtime(format!("sfx: there is no sound {n}")));
            };
            s.voices[int(ch.unwrap_or(0.0)).rem_euclid(4) as usize] = Some(Synth::new(params));
            s.played[n.floor() as usize] += 1;
            Ok(())
        })?)?;
        let s = st.clone();
        g.set("rnd", lua.create_function(move |lua, n: Option<f64>| {
            let r = s.borrow_mut().rnd();
            match n {
                None => (r >> 11) as f64 / (1u64 << 53) as f64,
                Some(n) if n >= 1.0 => return (r % n.floor() as u64).into_lua(lua),
                Some(_) => 0.0,
            }
            .into_lua(lua)
        })?)?;
        lua.load(PRELUDE).exec()?;
        Ok(lua)
    }

    fn call(&mut self, name: &str) {
        if self.error.is_some() {
            return;
        }
        self.cpu.set(0);
        if let Ok(f) = self.lua.globals().get::<Function>(name) {
            let result = f.call::<()>(());
            self.check(result);
        }
    }

    /// On a script error: stop the game, silence it and draw the error screen.
    fn check(&mut self, result: mlua::Result<()>) {
        let Err(e) = result else { return };
        // The first line is the message; the rest is a Rust-side traceback.
        let full = e.to_string();
        let msg = full.lines().next().unwrap_or("error").trim_start_matches("runtime error: ").to_string();
        let mut wrapped = String::from("SCRIPT ERROR\n\n");
        for (i, ch) in msg.chars().enumerate() {
            if i > 0 && i % 38 == 0 {
                wrapped.push('\n');
            }
            wrapped.push(ch);
        }
        let mut s = self.st.borrow_mut();
        s.fb.fill(0);
        s.text(&wrapped, 4, 4, 6, 1);
        s.voices = [None, None, None, None];
        self.error = Some(msg);
    }

    /// Advance one frame (1/60 s). `buttons` is a mask of LEFT, RIGHT, UP, DOWN, A, B.
    pub fn tick(&mut self, buttons: u8) {
        {
            let mut s = self.st.borrow_mut();
            s.prev = s.btn;
            s.btn = buttons;
            // The first press seeds rnd: a person gets a new run each time, the same
            // scripted input gets the same run.
            if buttons != 0 && !self.seeded {
                self.seeded = true;
                s.rng = s.rng.wrapping_add((self.frame + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93)) | 1;
            }
        }
        self.frame += 1;
        self.call("update");
        self.call("draw");
    }

    /// Lines the cart passed to `trace()` since the last call.
    pub fn traces(&mut self) -> Vec<String> {
        std::mem::take(&mut self.st.borrow_mut().trace)
    }

    /// How many times each sound has been played.
    pub fn sfx_counts(&self) -> Vec<u32> {
        self.st.borrow().played.clone()
    }

    /// Every sound of the cart, rendered to samples at SAMPLE_RATE.
    pub fn render_sounds(&self) -> Vec<Vec<f32>> {
        self.cart.sounds.iter().map(|p| Synth::new(*p).collect()).collect()
    }

    /// Test tooling: run extra Lua inside the cart's VM. It sees the cart's globals.
    pub fn exec(&mut self, code: &str, name: &str) {
        if self.error.is_none() {
            self.cpu.set(0);
            let result = self.lua.load(code).set_name(format!("={name}")).exec();
            self.check(result);
        }
    }

    /// Test tooling: call the global `bot(frame)` if there is one and return the buttons it
    /// asks for, as letters from `lrudab`.
    pub fn bot(&mut self, frame: u32) -> Option<String> {
        if self.error.is_some() {
            return None;
        }
        self.cpu.set(0);
        let f = self.lua.globals().get::<Function>("bot").ok()?;
        match f.call::<Option<String>>(frame) {
            Ok(held) => held,
            Err(e) => {
                self.check(Err(e));
                None
            }
        }
    }

    /// The script error that stopped the game, if any.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The screen as W*H palette indexes.
    pub fn pixels(&self) -> Vec<u8> {
        self.st.borrow().fb.clone()
    }

    /// The screen as W*H 0x00RRGGBB values.
    pub fn frame(&self, out: &mut [u32]) {
        for (o, &c) in out.iter_mut().zip(&self.st.borrow().fb) {
            *o = PALETTE[c as usize & 15];
        }
    }

    /// Fill `out` with the next mono samples at SAMPLE_RATE.
    pub fn audio(&mut self, out: &mut [f32]) {
        let mut s = self.st.borrow_mut();
        for o in out.iter_mut() {
            *o = 0.0;
            for v in s.voices.iter_mut() {
                match v.as_mut().and_then(|synth| synth.next()) {
                    Some(sample) => *o += sample,
                    None => *v = None,
                }
            }
            *o = o.clamp(-1.0, 1.0);
        }
    }
}

use mlua::IntoLua;

#[cfg(test)]
mod tests {
    use super::*;

    fn cart(code: &str) -> String {
        format!("dram 1\ntitle: t\nauthor: a\nmodel: m\n--- prompt\n--- sprites\n44444444\n4......4\n4......4\n4......4\n4......4\n4......4\n4......4\n44444444\n--- sounds\n0,0,0.05,0.45,0.35,0.55,0,0,0,0,0,0.4,0.55,0,0,0,0,0,1,0,0,0,0\n--- code\n{code}")
    }

    #[test]
    fn draws_and_reads_input() {
        let mut c = Console::load(&cart(
            "x = 0\nfunction update() if btn(1) then x = x + 1 end if btnp(4) then sfx(0) end end\nfunction draw() cls(1) spr(0, x, 0) pix(159.9, 143, 6) pix(-1, 999, 6) text('hi', 0, 20) end",
        ))
        .unwrap();
        c.tick(RIGHT | A);
        c.tick(RIGHT);
        assert_eq!(c.error(), None);
        let p = c.pixels();
        assert_eq!((p[0], p[2], p[W + 3], p[9], p[10]), (1, 4, 1, 4, 1));
        assert_eq!(p[W * H - 1], 6);
        assert_eq!(p[20 * W], 4); // top left of the H glyph
        let mut audio = [0.0; SAMPLES_PER_TICK];
        c.audio(&mut audio);
        assert!(audio.iter().any(|s| *s != 0.0));
    }

    #[test]
    fn runaway_and_broken_scripts_stop_with_an_error() {
        let mut c = Console::load(&cart("function update() while true do end end")).unwrap();
        assert_eq!(c.error(), None);
        c.tick(0);
        assert!(c.error().unwrap().contains("out of CPU"), "{:?}", c.error());
        assert!(c.pixels().contains(&6)); // error screen is drawn


        let c = Console::load(&cart("t = {}\nwhile true do t[#t + 1] = string.rep('x', 1000000) end")).unwrap();
        assert!(c.error().unwrap().contains("memory"), "{:?}", c.error());

        let c = Console::load(&cart("\nlocal x = = 1")).unwrap();
        assert!(c.error().unwrap().contains("cart:19:"), "{:?}", c.error()); // real cart line

        let c = Console::load(&cart("function init() spr(7, 0, 0) end")).unwrap();
        assert!(c.error().unwrap().contains("no sprite 7"), "{:?}", c.error());
    }

    #[test]
    fn v1_additions() {
        let code = "score = 0\nfunction update() if btnp(4) then score = score + 1 trace('score', score) end end\nfunction draw() cls(0) circ(80, 72, 10, 6, true) circ(20, 20, 5, 8) text('I', 100, 0, 4, 3) pix(0, 0, rnd(15) + 1) end";
        let mut c = Console::load(&cart(code)).unwrap();
        c.exec("function bot(f) if score < 2 and f % 2 == 0 then return 'a' end end", "bot");
        let mut first = Vec::new();
        for f in 0..10 {
            let held = c.bot(f).map_or(0, |_| A);
            c.tick(held);
            first.push(c.pixels()[0]);
        }
        assert_eq!(c.error(), None);
        assert_eq!(c.traces(), ["score 1", "score 2"]); // the bot reacted to the cart's state
        let p = c.pixels();
        assert_eq!((p[72 * W + 80], p[72 * W + 90], p[72 * W + 91], p[62 * W + 80]), (6, 6, 0, 6));
        assert_eq!((p[20 * W + 25], p[20 * W + 20], p[15 * W + 20]), (8, 0, 8)); // outline only
        assert_eq!((p[100], p[2 * W + 108], p[3 * W + 100], p[3 * W + 103]), (4, 4, 0, 4)); // 3x glyph

        // a press on a different frame gives a different random sequence
        let mut d = Console::load(&cart(code)).unwrap();
        let mut second = Vec::new();
        for f in 0..10 {
            d.tick(if f == 5 { A } else { 0 });
            second.push(d.pixels()[0]);
        }
        assert_ne!(first, second);
    }

    #[test]
    fn sandbox_and_seeded_random() {
        let code = "assert(not io and not os and not require and not load and not dofile and not print and not pcall and not xpcall)\nr = {rnd(6), rnd(6), rnd(6), rnd(), math.random(1, 6)}\nfunction draw() cls(0) for i = 1, 3 do pix(i, 0, r[i] + 1) end end";
        let run = || {
            let mut c = Console::load(&cart(code)).unwrap();
            c.tick(0);
            assert_eq!(c.error(), None);
            c.pixels()
        };
        assert_eq!(run(), run());
    }
}

#[test]
fn hello_cart_matches_its_golden_frame() {
    let mut c = Console::load(include_str!("../../../carts/hello.dram")).unwrap();
    for _ in 0..60 {
        c.tick(RIGHT);
    }
    assert_eq!(c.error(), None);
    // FNV-1a of the screen. If a deliberate change to the cart, font or drawing breaks this,
    // look at `dram shot carts/hello.dram` and paste the new value.
    let hash = c.pixels().iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    assert_eq!(hash, 0x9a6f0d97de5f82ba, "new hash: {hash:#x}");
}
