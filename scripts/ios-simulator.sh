#!/bin/zsh
# Builds the game for the iPhone simulator, starts it there with its telemetry, and saves a picture.
#
# Usage: scripts/ios-simulator.sh [picture.png]
#
# It needs Xcode with an iOS simulator (xcodebuild -downloadPlatform iOS, about 8 GB) and the Rust target
# aarch64-apple-ios-sim. Two things are worked around here, for the simulator only (ADR 0046):
# - wgpu 31 tries indirect command buffers on every GPU, and the simulator stops the app that does: the
#   game is built with a copy of wgpu-hal that does not try there;
# - an app built with the SDK of iOS 27 must adopt the scenes of UIKit, which winit 0.30 does not: the
#   program declares the SDK before.
set -euo pipefail

cd ${0:A:h}/..
readonly picture=${1:-ios-simulator.png}
readonly work=$PWD/target/ios-simulator app=$PWD/target/ios-simulator/HiraHira.app
readonly target=aarch64-apple-ios-sim name=fun.keepcalm.hirahira oldest=16.0 declared=26.0

# A command of the simulator, which can hang: stopped after the given seconds.
simulator() { perl -e 'alarm shift; exec @ARGV' $1 xcrun simctl ${@:2} }

rm -rf $work
mkdir -p $app
cargo fetch --quiet --locked
hal=$(cargo metadata --format-version 1 --locked |
  python3 -c 'import json, sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "wgpu-hal"))')
cp -R ${hal:h} $work/wgpu-hal
chmod -R u+w $work/wgpu-hal
readonly rule='    !is_virtual && !tier1_mac' adapter=$work/wgpu-hal/src/metal/adapter.rs
grep -qx -- $rule $adapter || { print -u2 "wgpu-hal has changed: see whether the simulator still needs this"; exit 1 }
sed -i '' "s/^$rule\$/& \&\& !cfg!(target_env = \"sim\")/" $adapter

# The copy changes the lock file, which is put back.
cp Cargo.lock $work/Cargo.lock
trap 'cp $work/Cargo.lock Cargo.lock' EXIT
IPHONEOS_DEPLOYMENT_TARGET=$oldest cargo build --release --package hirahira --target $target \
  --config "patch.crates-io.wgpu-hal.path=\"$work/wgpu-hal\""

cp ios/Info.plist $app/
xcrun vtool -set-build-version iossim $oldest $declared -replace -output $app/hirahira target/$target/release/hirahira
codesign --sign - --force $app/hirahira

device=$(simulator 60 list devices available --json | python3 -c '
import json, sys
phones = [d for of in json.load(sys.stdin)["devices"].values() for d in of if d["name"].startswith("iPhone")]
phones.sort(key=lambda d: d["state"] != "Booted")
print(phones[0]["udid"] if phones else "")')
[[ -n $device ]] || { print -u2 "no iPhone in the simulator"; exit 1 }
simulator 300 bootstatus $device -b >/dev/null
simulator 60 install $device $app
SIMCTL_CHILD_HIRAHIRA_TELEMETRY=1 simulator 20 launch --console-pty --terminate-running-process $device $name &
sleep 15
simulator 30 io $device screenshot $picture
wait || true
print "the picture is in $picture; the simulator is still on: xcrun simctl shutdown $device"
