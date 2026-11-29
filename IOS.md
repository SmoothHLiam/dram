# Dram on the iPhone

The app in `ios/` is a thin Swift shell over the same Rust core as every other screen: a menu of the bundled carts, the screen, a touch D-pad with A and B, a Pause button and sound.

## Build

Needs Xcode, and once:

```
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
brew install xcodegen
```

Then:

```
ios/build.sh
open ios/Dram.xcodeproj
```

`build.sh` builds the core for the simulator and for a phone, and generates the Xcode project from `ios/project.yml`. Run it again after changing Rust code or adding a cart. In Xcode, pick a simulator and press Run.

## On your own phone

1. In Xcode, select the Dram target, then Signing & Capabilities.
2. Pick your team. A free Apple ID works.
3. Change the bundle identifier to one of your own, such as `com.yourname.dram`.
4. Plug in the phone, pick it as the run destination and press Run.
5. The first time, the phone asks you to trust the developer: Settings, General, VPN & Device Management.

With a free Apple ID the app stops opening after seven days; run it from Xcode again to renew it.

## Carts

Every `.dram` file in `carts/` is bundled into the app when it is built.
