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
- **160 x 144 pixels, 16 colors.** Sprites are 8 x 8. Text is 4 x 6 per character, 40 characters across; `text` takes a scale for titles. Design for that size; do not shrink a big design.
- **Random numbers repeat until the first button press.** Do not decide the level layout on the title screen; decide it when play starts.
- **The whole cart is under 65,536 bytes.** Small and complete beats big and broken.
- **It is Lua 5.4.** `math.atan(y, x)` takes two arguments and there is no `atan2`. `//` is integer division. Integers and floats are different; `text` and `..` accept both.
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
# menu confirm
0,0,0.04,0,0.12,0.5,0,0,0,0,0,0,0,0.5,0,0,0,0,1,0,0,0,0
# win
0,0,0.25,0.3,0.4,0.4,0,0.12,0,0,0,0,0,0.5,0,0,0,0,1,0,0,0,0
```

The numbers that matter most: 3 to 5 are how long it holds and fades, 6 is the pitch (0.2 low, 0.6 high), 8 slides the pitch up (positive) or down (negative). All are between -1 and 1. Change one at a time and read what `dram check` says about the result.

Use a different channel (0-3) for sounds that should overlap.

## Check your work

You can see your game, read values out of it and play it with a script. Use all three.

`dram` is the console's program. In a checkout of the Dram repository, build it with `cargo build --release -p dram-desktop` and call it as `./target/release/dram`.

```
dram check NAME.dram
dram shot NAME.dram --frames 300 --input 30:a,31:-,60:r,120:ra -o NAME.png
dram shot NAME.dram --frames 3600 --bot NAME-bot.lua --at 60,600,1800 -o NAME.png
```

`check` validates the cart, runs 60 frames with no input, and describes each sound: its length, peak level and rough pitch at the start and end. You cannot hear the sounds, so read those lines. A collect sound should be short and rise; a lose sound should fall.

`shot` runs headless, saves the last screen and exits non-zero on a script error. It prints every `trace()` line with its frame, and ends with how many times each sound played. A sound at `x0` after a long run is a sound the game never reaches.

- `--frames N` runs `update()` N times. Frames count from 0.
- `--input 30:a,31:-` holds A during frame 30 only, so `btnp(4)` is true in the 31st `update()`. Each entry holds until the next one, so `60:r` alone holds right to the end. Letters are `l r u d a b`; `-` is nothing held.
- `--at 60,600` also saves `NAME-60.png` and `NAME-600.png`, the screen after that many frames.
- `--wav FILE` saves the sound of the run for a person to listen to.
- `--bot FILE` plays the game for you. The file is Lua that runs inside the cart. Each frame `shot` calls its `bot(frame)` and holds the buttons in the string it returns, such as `"ra"`. If it returns nil, `--input` applies.

The bot is ordinary Lua in the cart's own VM: it can call `trace`, `math` and anything else the cart can, and keep its own variables between frames. It sees the cart's globals but not its locals. To let a bot play well enough to reach the win screen, keep the few values it needs in globals. It can also set them, which is the quick way to test a late level:

```lua
-- NAME-bot.lua: follow the ball, press A when a new ball is waiting
function bot(f)
  if f == 0 then level = 5 end          -- jump to the last level
  if state == "win" or state == "over" then
    if not ended then ended = true trace("reached", state) end
    return ""                             -- stay here so the last shot is the end screen
  end
  if state ~= "play" then return f % 30 == 0 and "a" or "" end
  if ball_x < paddle_x then return "l" elseif ball_x > paddle_x + 16 then return "r" end
  return ""
end
```

Do not call `rnd` in a bot; it would change the game's random numbers.

Before you deliver:

- `check` passes and every sound reads the way you meant it.
- A shot of the title screen reads well.
- A shot taken during play, with input, shows the game working.
- A long run (`--frames 3600` with a bot or some input) ends without a script error.
- You have looked at a shot of the lose screen and, if the game has one, the win screen, reached on the real cart with a bot.
- Every sound has played at least once across your runs.
- The twist decides the result: a bot that ignores the twist does clearly worse than one that uses it.
