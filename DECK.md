# Dram on the Steam Deck

The Deck runs the Linux build of `dram`. The built-in controls work as a gamepad: D-pad or left stick, A, B, and Start to pause.

## Get the build

Download `dram-linux-x86_64.tar.gz` from the [latest release](https://github.com/SmoothHLiam/dram/releases/latest). It holds `dram`, the `carts` folder and this file.

To build on a Linux machine instead:

```
sudo apt-get install libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev libx11-dev
cargo build --release -p dram-desktop
```

## Install

1. Switch the Deck to Desktop Mode (Steam button, Power, Switch to Desktop).
2. Extract the download into `/home/deck`, so you get `/home/deck/dram`.
3. Open Konsole and run `chmod +x /home/deck/dram/dram`.
4. In Steam, choose Games, then Add a Non-Steam Game, then Browse, and pick `/home/deck/dram/dram`.
5. Return to Gaming Mode and start it from Library, Non-Steam.

It opens a menu of the carts in the `carts` folder. Up and down move, A plays, Start pauses, and Select goes back to the menu. Select on the menu quits. To add a game, drop its `.dram` file into `carts`.

## If it does not start

Run it from Konsole to see why:

```
/home/deck/dram/dram
```

It prints the reason. "No such file or directory" for `carts` means the `carts` folder is not beside the program. "Permission denied" means step 3 was missed.

## If the controls do nothing

Dram reads a gamepad. In Gaming Mode, open the entry's controller settings and pick the Gamepad layout.

In Desktop Mode the Deck's buttons act as a keyboard and mouse instead: the D-pad sends arrow keys, A sends Enter and B sends Escape. Dram takes Enter as A, so the menu works, but B then means "back", not B. Play from Gaming Mode.

When run from Konsole, Dram prints a `gamepad:` line for each gamepad it found. No such line means it sees none.
