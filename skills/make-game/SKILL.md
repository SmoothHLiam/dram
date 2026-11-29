---
name: make-game
description: Write a complete game for Dram, a tiny fantasy console built for AI agents (160x144, 16 colors, one Lua script, one text file). Use when the user asks for a Dram game or cartridge, a .dram file, or a small retro game "in Dram".
---

# Make a Dram game

A Dram game is one text file, a `.dram` cartridge, holding the prompt, the sprites, the sounds and one Lua script. You write that file and check it with the `dram` program. You can see your game and play it with a script, so do not deliver anything you have not run.

## 1. Find the `dram` program

Run `command -v dram || ls ~/.local/bin/dram`. If neither finds it, it needs installing. Tell the user what you are about to install and from where, and wait for their yes. Then:

- **macOS or Linux:** `sh ${CLAUDE_PLUGIN_ROOT}/install.sh` downloads the latest release from https://github.com/SmoothHLiam/dram, checks its checksum and puts `dram` in `~/.local/bin`.
- **Windows:** download `dram-windows-x86_64.zip` from https://github.com/SmoothHLiam/dram/releases/latest and extract it; the program is `dram\dram.exe`.
- **Anywhere with Rust:** `cargo install --git https://github.com/SmoothHLiam/dram dram-desktop`.

If `~/.local/bin` is not on PATH, call the program by its full path. On a bare Linux server, if it fails to start for a missing library, install `libasound2` and `libudev1`.

## 2. Read the machine and the contract

Read both files in full before writing anything. They are short on purpose.

- `${CLAUDE_PLUGIN_ROOT}/SPEC.md` is the whole machine: limits, cartridge format, every function.
- `${CLAUDE_PLUGIN_ROOT}/AUTHORING.md` is the contract every game meets, how Dram differs from a browser game, and how to check your work.

`${CLAUDE_PLUGIN_ROOT}/carts/hello.dram` is a small working cartridge if you want to see the format once. It is a format example only: it has no title screen, goal or end screen, so it does not meet the contract.

## 3. Write the cartridge

- Write it in the user's working directory as `NAME.dram`, not inside the plugin.
- Put the user's request in the `--- prompt` section word for word. Set `model:` to the model you are.
- If the request needs something the console lacks (a mouse, more buttons, a bigger screen), redesign for six buttons. `AUTHORING.md` says how.

## 4. Check it

Follow "Check your work" in `AUTHORING.md`. At the least:

```
dram check NAME.dram
dram shot NAME.dram --frames 600 --input 30:a,31:- --at 20,300 -o NAME.png
```

Open the images and look at them. Write a small bot (`--bot`) to reach the end screens. Fix what you find and run again. Delete the images and bot files when you are done unless the user wants them.

## 5. Hand it over

Tell the user:

- how to play: `dram run NAME.dram` (arrows move, Z is A, X is B, P pauses, Esc quits; a gamepad works too)
- the twist, in one line
- what you checked, and what you could not. You cannot hear sound, so say so.
