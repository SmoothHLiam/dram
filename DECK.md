# Dram on the Steam Deck

The Deck runs the Linux build of `dram`. The built-in controls work as a gamepad: D-pad or left stick, A, B, and Start to pause.

## Get the build

The `linux` workflow in `.github/workflows/linux.yml` builds it on every push. Download the `dram-linux-x86_64` artifact from the run. It holds `dram`, the `carts` folder and this file.

To build on a Linux machine instead:

```
sudo apt-get install libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev libx11-dev
cargo build --release -p dram-desktop
```

## Install

1. Switch the Deck to Desktop Mode (Steam button, Power, Switch to Desktop).
2. Unzip the artifact to `/home/deck/dram`.
3. Open Konsole and run `chmod +x /home/deck/dram/dram`.
4. In Steam, choose Games, then Add a Non-Steam Game, then Browse, and pick `/home/deck/dram/dram`.
5. Open the new entry's Properties. Set the launch options to the cart to play:

   ```
   run /home/deck/dram/carts/ember.dram
   ```

6. Return to Gaming Mode and start it from Library, Non-Steam.

To quit, press the Steam button and choose Exit game.

One Steam entry plays one cart. To play another, change the launch options, or add `dram` again and rename the entry.

## If the controls do nothing

Open the entry's controller settings and pick the Gamepad layout. Dram reads a gamepad, not keyboard keys sent by Steam.
