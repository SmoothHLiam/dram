# Milestone 4 findings: nine games

2026-11-28. Nine fresh agents each got `SPEC.md`, `AUTHORING.md` and one prompt built from the genre and twist of a game in [claude-games](https://github.com/SmoothHLiam/claude-games). None saw the HTML versions. Play the pairs at `web/compare.html`.

## Results

| Cart | Bytes | `check` | 7,200 frames of random input | Agent reached the win or end screen on the real cart |
| --- | --- | --- | --- | --- |
| flipside | 7,522 | pass | no error | lose screen (score loop, no win) |
| chromashift | 7,714 | pass | no error | lose only; win seen on a modified copy |
| gravlasso | 17,163 | pass | no error | lose only; waves 3 to 6 never ran |
| gemini | 8,769 | pass | no error | lose screen (score loop, no win) |
| aegis | 11,750 | pass | no error | lose only; win seen on a modified copy |
| tempo | 10,884 | pass | no error | lose only; win seen on a modified copy |
| encore | 9,550 | pass | no error | lose only; win seen on a modified copy |
| ember | 10,910 | pass | no error | lose only; win seen on a modified copy |
| lumen | 9,618 | pass | no error | lose only; win seen on a modified copy |

- Nine of nine carts were delivered and none needed a second attempt.
- No cart hit the size, CPU or memory limit. The largest uses 26% of the 64 KB cap.
- The tools threw no errors. Two agents wrote a script bug (a nil compare, an index at frame 0); `shot` caught both.
- Whether the games are fun, fair or better than the HTML versions is not known. No human has played them and no agent heard any sound.

## What the agents struggled with

Counts are agents out of nine.

### Tooling

| Problem | Agents | Possible fix |
| --- | --- | --- |
| Sound cannot be heard or inspected | 9 | `dram shot --wav`, or a waveform image |
| No way to read a value out of a headless run | 8 | A `trace()` that `shot` prints |
| Scripted input cannot react, so late game and win screens are unreachable | 8 | Let a Lua snippet drive input, or set a global before the run |
| `shot` saves only the last frame | 6 | `--at 120,700,1780` |
| Which `update()` an `--input` frame lands on is not stated | 2 | Document it |
| `check` passed a cart that crashed on its first `update()` | 1 | Have `check` run a few frames |
| `shot` prints "wrote" before the script error | 1 | Print the error first |

### Spec and guide gaps

| Problem | Agents | Possible fix |
| --- | --- | --- |
| Which glyphs the font has is not listed | 5 | List them in `SPEC.md` |
| `#` comments in `--- sounds` are not documented | 5 | Say so in `SPEC.md` |
| Error line numbers count from the top of the file, unstated | 2 | Say so in `SPEC.md` |
| `M` reads like `N` or `H` | 2 | Redraw the glyph, or move to a 5-wide font |
| `hello.dram` names keyboard keys, the guide says A and B | 1 | Fix the cart text |

### The machine

| Problem | Agents | Possible fix |
| --- | --- | --- |
| No aiming input forced a redesign | 6 | None. This is the console's character. Extend the guide's advice for games where moving has a cost. |
| No circle primitive | 6 | `circ(x, y, r, c, fill)` |
| No text scale or width helper; big titles are hand-built | 6 | A scale argument on `text` |
| Fixed `rnd` seed makes every run identical | 6 | Seed from the frame of the first button press, or expose `seed(n)` |
| `sfx` has no volume or pitch | 3 | Optional arguments on `sfx` |
| Sprites are 8 x 8 only | 2 | Width and height in tiles on `spr` |
| No clipping, no palette steps for light | 1 | Leave out |
