#!/bin/sh
# Build the Rust core for the simulator and for a phone, then generate the Xcode project.
# Needs: rustup target add aarch64-apple-ios aarch64-apple-ios-sim; brew install xcodegen
set -e
# match the app's deployment target so the linker does not warn about the bundled Lua
export IPHONEOS_DEPLOYMENT_TARGET=17.0
cd "$(dirname "$0")/.."
cargo build --release -p dram-ios --target aarch64-apple-ios-sim
cargo build --release -p dram-ios --target aarch64-apple-ios
cd ios
xcodegen generate
echo "built. open ios/Dram.xcodeproj, or run it in the simulator from Xcode."
