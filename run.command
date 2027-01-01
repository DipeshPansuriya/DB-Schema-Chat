#!/bin/sh
# The app at http://127.0.0.1:5080
# ./run.command --reset-password <email> prints a new password for that account and ends.
cd "$(dirname "$0")" || exit 1
exec cargo run --release --offline --locked -p dbsc-app -- "$@"
