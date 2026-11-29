<p align="center"><img src="assets/logo.png" width="320" alt="Dram logo: a small glass of whisky drawn in pixels above the word DRAM and the console's 16 colors"></p>

# Dram

A fantasy console whose intended game developer is an AI agent.

One rule defines it: **a whole game, with its art and sound, fits in a single context window.** The agent never works on a fragment. It sees the entire cartridge every time it makes a change.

| Part | Limit |
| --- | --- |
| Display | 160 x 144 pixels, 16 fixed colors |
| Sprites | 8 x 8, written as text |
| Sound | 4 channels, each sound one line of sfxr numbers |
| Input | D-pad, A, B |
| Code | One Lua 5.4 script |
| Cartridge | One text file, 64 KB at most, with the prompt that made it inside |

- [SPEC.md](SPEC.md) is the whole machine.
- [MANIFESTO.md](MANIFESTO.md) is why it exists.
- [FINDINGS.md](FINDINGS.md) is the test: nine agents wrote nine games, and all nine worked first time.

## Play

Ten cartridges are in [`carts/`](carts). Nine were written by agents; `hello.dram` was written by hand.

**In your browser, now:** https://smoothhliam.github.io/dram/

Any cartridge plays from a link. Add `?cart=` and the address of a `.dram` file, for example one in your own repository:

```
https://smoothhliam.github.io/dram/?cart=https://raw.githubusercontent.com/SmoothHLiam/dram/main/carts/ember.dram
```

**Desktop.** On macOS or Linux, this installs the `dram` program into `~/.local/bin`:

```
curl -fsSL https://raw.githubusercontent.com/SmoothHLiam/dram/main/install.sh | sh
```

Then, from a copy of this repository, `dram run carts/ember.dram`.

On Windows, download `dram-windows-x86_64.zip` from the [latest release](https://github.com/SmoothHLiam/dram/releases/latest). Every download includes the carts. To build from source instead, with [Rust](https://rustup.rs): `cargo build --release -p dram-desktop`, which gives `./target/release/dram`.

Arrows move, Z or Enter is A, X is B, P pauses, Esc quits. A gamepad works too. Copy `carts/` next to the `dram` program and start it with no arguments to get a menu.

**Browser, built yourself.** Needs [Emscripten](https://emscripten.org) and `rustup target add wasm32-unknown-emscripten`.

```
web/build.sh
python3 -m http.server -d web 8000
```

Then open `http://localhost:8000/?cart=carts/ember.dram`.

**Steam Deck.** See [DECK.md](DECK.md).

**iPhone.** See [IOS.md](IOS.md).

## Have an agent write a game

**With Claude Code**, install the plugin once:

```
/plugin marketplace add SmoothHLiam/dram
/plugin install dram@dram
```

Then ask for a game in any session: "make me a Dram game about a lighthouse keeper". The skill finds or installs the `dram` program, reads the spec, writes the cartridge and checks it.

**With any other agent**, do the same by hand:


Give it [SPEC.md](SPEC.md), [AUTHORING.md](AUTHORING.md), the `dram` program and one line describing a game. For example:

> Write a Dram cartridge at `carts/drift.dram`. Read SPEC.md and AUTHORING.md first. The game: a top-down racer where the track is drawn by the car in front of you.

The agent can check its own work without a person:

```
dram check carts/drift.dram
dram shot carts/drift.dram --frames 600 --input 30:a,31:-,60:r -o shot.png
```

`check` validates the cartridge and describes each sound in numbers. `shot` runs the game with no window, saves the screen as an image, and can be driven by a Lua bot that plays the game. [AUTHORING.md](AUTHORING.md) explains both.

## How it is built

`crates/dram-core` is the whole console: cartridge parser, Lua sandbox, drawing and sound. It has no window, sound device or clock. Every screen is a thin shell around it.

| Folder | What it is |
| --- | --- |
| `crates/dram-core` | The console |
| `crates/dram-desktop` | The `dram` program: `run`, `check`, `shot` |
| `crates/dram-web`, `web/` | The browser player |
| `crates/dram-ios`, `ios/` | The iPhone app |
| `carts/` | The cartridges |

Run the tests with `cargo test`.

The logo is a cartridge too: [`assets/logo.dram`](assets/logo.dram), rendered by `dram shot`.

## Credits

The sound synthesizer is a port of DrPetter's sfxr. The nine agent-written games reuse ideas from [claude-games](https://github.com/SmoothHLiam/claude-games).

## Licence

[MIT](LICENSE).
