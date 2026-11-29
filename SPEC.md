# Dram spec v1.0

Dram is a fantasy console whose intended game developer is an AI agent.
One rule defines it: **a whole game, with its art and sound, fits in a single context window.**

Status: final. Version 0.1 was revised once, on 2026-11-28, after nine agents each wrote a game against it. `FINDINGS.md` records what they hit and what changed.

## The machine

| Part | Limit |
| --- | --- |
| Display | 160 x 144 pixels, 16 fixed colors |
| Sprites | 8 x 8 pixels, up to 256 per cart |
| Sound | 4 channels, up to 64 sounds per cart, each one line of sfxr parameters |
| Input | D-pad, A, B |
| Code | One Lua 5.4 script |
| Cart size | 65,536 bytes for the whole file (about 16k tokens) |
| Timing | Fixed 60 updates per second. There is no delta time. |
| CPU | 2,000,000 Lua VM instructions per frame |
| Memory | 16 MB of Lua heap |

A cart that breaks a limit does not run. A script that errors or runs out of CPU stops, and the screen shows the error.

## Palette

| Index | Hex | Name | Index | Hex | Name |
| --- | --- | --- | --- | --- | --- |
| 0 | `#0b0b12` | black | 8 | `#f6d357` | yellow |
| 1 | `#2b2d42` | slate | 9 | `#8a5a3c` | brown |
| 2 | `#5c5f77` | grey | a | `#2e7d4f` | dark green |
| 3 | `#a9adc1` | light grey | b | `#6cc24a` | green |
| 4 | `#f4f4f4` | white | c | `#1f4e9c` | dark blue |
| 5 | `#7a2e3b` | maroon | d | `#3fa7e0` | blue |
| 6 | `#d1344b` | red | e | `#7b4bb3` | purple |
| 7 | `#f08a3c` | orange | f | `#f29ac0` | pink |

## Cartridge

A cartridge is one UTF-8 text file ending in `.dram`. The parts come in this order:

```
dram 1
title: Hello
author: someone
model: the model that wrote it
--- prompt
The exact request that produced the game.
--- sprites
# 0 (lines starting with # are comments)
..4444..
.444444.
44044044
44444444
44444444
4.4444.4
.4....4.
..4444..
--- sounds
0,0,0.3,0.4,0.3,0.5,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0
--- code
function update() end
function draw() cls(0) spr(0, 76, 68) end
```

- **Header.** `title`, `author` and `model` are required.
- **Prompt.** Free text. It is part of the game: anyone can read how the game came to exist.
- **Sprites.** Each sprite is 8 lines of 8 characters. `0`-`9` and `a`-`f` are palette indexes, `.` is transparent. Sprites are numbered from 0 in file order. Blank lines are ignored.
- **Comments.** In the sprites and sounds parts, a line starting with `#` is a comment.
- **Sounds.** One sound per line, numbered from 0. A sound is 23 comma-separated numbers in jsfxr order:
  `wave_type` (0 square, 1 sawtooth, 2 sine, 3 noise), `env_attack`, `env_sustain`, `env_punch`, `env_decay`, `base_freq`, `freq_limit`, `freq_ramp`, `freq_dramp`, `vib_strength`, `vib_speed`, `arp_mod`, `arp_speed`, `duty`, `duty_ramp`, `repeat_speed`, `pha_offset`, `pha_ramp`, `lpf_freq`, `lpf_ramp`, `lpf_resonance`, `hpf_freq`, `hpf_ramp`.
- **Code.** Everything after `--- code` to the end of the file.

## Lua

The script defines up to three global functions. All are optional.

| Callback | Called |
| --- | --- |
| `init()` | Once, after the script loads |
| `update()` | 60 times per second |
| `draw()` | After each `update()` |

The console provides these functions. Coordinates are pixels from the top left. Numbers are floored. Drawing outside the screen is clipped.

| Function | Does |
| --- | --- |
| `cls(c)` | Fill the screen with color `c` (default 0) |
| `pix(x, y, c)` | Set one pixel |
| `line(x0, y0, x1, y1, c)` | Draw a line |
| `rect(x, y, w, h, c, fill)` | Draw a rectangle outline, or a filled one if `fill` is true |
| `spr(n, x, y, flip_x, flip_y)` | Draw sprite `n` with its top left at `x, y` |
| `circ(x, y, r, c, fill)` | Draw a circle outline with center `x, y` and radius `r`, or a filled one if `fill` is true. It is `2r + 1` pixels across. |
| `text(s, x, y, c, scale)` | Draw text. Glyphs are 3 x 5 in a 4 x 6 cell, so the screen holds 40 x 24 characters. `scale` (1 to 8, default 1) multiplies the size: at 2 a character cell is 8 x 12. The font has the printable ASCII characters, 32 to 126. Lowercase draws as uppercase, anything else draws as `?`. `\n` starts a new line. |
| `btn(b)` | True while button `b` is held |
| `btnp(b)` | True only on the frame button `b` went down |
| `sfx(n, ch)` | Play sound `n` on channel `ch` (0-3, default 0), replacing what that channel was playing |
| `rnd(n)` | Random integer from 0 to `n - 1`. With no argument, a float from 0 up to 1. The generator is reseeded on the frame the player first presses a button, so each play differs, and the same input on the same frames always gives the same run. Numbers drawn before that first press are the same every time. |
| `trace(...)` | Write the values to the developer's log. Players never see it. |

Buttons: 0 left, 1 right, 2 up, 3 down, 4 A, 5 B.

From the Lua standard library only `math`, `string` and `table` are present, plus the basic functions (`pairs`, `ipairs`, `type`, `tostring`, `tonumber`, `select`, `error`, `assert`, `setmetatable`, and so on). `math.random` is replaced by the seeded `rnd` generator. There is no `io`, `os`, `require`, `load`, `dofile`, `print`, `pcall` or `xpcall`. An error always stops the game. The line number in an error message counts from the first line of the cart file.

## Pause

Pause belongs to the console, not the cart. The player's device has a pause control that stops `update()` and `draw()` from being called. A cart cannot detect it.

## Not in the machine

Tilemaps, music, save data, mouse and palette changes. They are left out on purpose.
