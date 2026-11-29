# Authoring a Dram game

You write one file: a `.dram` cartridge. Read `SPEC.md` first. It is the whole machine, and it is short on purpose. This page is the contract every game meets.

## The contract

1. **Finished, not a prototype.** The game boots into a title screen, never straight into play.
2. **Title screen** shows the title, the twist in one line, the controls, and "press A".
3. **A twist.** One signature mechanic that changes how the genre plays. It must be felt in the first 10 seconds and must affect winning or losing.
4. **A clear goal** with a lose state, a win state, or a score loop. The HUD always shows how the player is doing.
5. **An end screen** shows the result and returns to play or the title on a button press.
6. **Sound** on every meaningful action: act, hit or collect, take damage, menu confirm, win or lose.
7. **Juice.** Every meaningful action gets a sound and a visual cue. Use particles on hits, a short screen shake on impacts, and score popups.
8. **The prompt goes in the cart verbatim**, in the `--- prompt` section. Set `model:` to the model you are.

Pause and mute are the console's job. Do not build them.

## How Dram differs from a browser game

- **Six buttons, nothing else.** D-pad, A and B. There is no mouse, no touch position and no keyboard. If the idea needs aiming, redesign it: aim along the last direction moved, auto-aim at the nearest target, or rotate with left and right.
- **No delta time.** `update()` runs exactly 60 times a second. Move things by a fixed amount per frame. Count time in frames.
- **160 x 144 pixels, 16 colors.** Sprites are 8 x 8. Text is 4 x 6 per character, 40 characters across. Design for that size; do not shrink a big design.
- **The whole cart is under 65,536 bytes.** Small and complete beats big and broken.
- **An error stops the game.** There is no `pcall`. Do not index `nil`; do not call `spr` or `sfx` with an id the cart does not define.

## Patterns that work

State machine, one variable:

```lua
local state = "title"   -- "title", "play", "over"
function update()
  if state == "title" then if btnp(4) then start() end
  elseif state == "play" then play_update()
  elseif btnp(4) then state = "title" end
end
```

Screen shake: keep `shake` in frames, add `rnd(3) - 1` to every world draw position while it is above zero, and subtract one per frame.

Particles: a table of `{x, y, vx, vy, life, c}`; move, age and `pix` them each frame; remove at `life <= 0`. Keep the count under a few hundred.

Sounds are 23 numbers (order in `SPEC.md`). Starting points to tweak:

```
# jump / act
0,0,0.15,0,0.25,0.35,0,0.25,0,0,0,0,0,0.5,0,0,0,0,1,0,0,0,0
# collect
0,0,0.05,0.45,0.35,0.55,0,0,0,0,0,0.4,0.55,0,0,0,0,0,1,0,0,0,0
# shoot
0,0,0.1,0,0.2,0.6,0.2,-0.3,0,0,0,0,0,0.5,0,0,0,0,1,0,0,0,0
# hit / explosion
3,0,0.2,0.3,0.4,0.15,0,-0.1,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0
# lose
1,0,0.3,0,0.5,0.3,0,-0.25,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0
```

Use a different channel (0-3) for sounds that should overlap.

## Check your work

You can see your game. Use it.

```
./target/release/dram check carts/NAME.dram
./target/release/dram shot carts/NAME.dram --frames 300 --input 30:a,31:-,60:r,120:ra -o shots/NAME.png
```

`check` validates the cart and runs the script and `init()`. `shot` runs headless with scripted input (`FRAME:BUTTONS`, buttons held from that frame on; `l r u d a b`, `-` for none), saves the screen, and exits non-zero on a script error. Open the PNG and look at it.

Before you deliver:

- `check` passes.
- A shot of the title screen reads well.
- A shot taken during play, with input, shows the game working.
- A long run (`--frames 3600` with some input) ends without a script error.
- You have looked at a shot of the end screen, or traced by hand how the game reaches it.
