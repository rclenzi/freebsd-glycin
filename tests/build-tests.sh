#!/bin/sh
# Build glycin's own test suite and test loader for run.sh.
#
# usage: build-tests.sh PORTDIR WRKSRC TARGET_DIR
# WRKDIRPREFIX and PORTSDIR have to be set as for building the port.
set -eu

environment=$(make -C "$1" -V CARGO_ENV)
mkdir -p "$3"
target=$(realpath "$3")
cd "$2"

# The same settings as in the port, except for the target directory
cargo() {
	eval "env $environment CARGO_PROFILE_RELEASE_PANIC=unwind CARGO_TARGET_DIR=$target cargo $*"
}

cargo test --release -p tests --no-run
cargo build --release -p glycin-test
