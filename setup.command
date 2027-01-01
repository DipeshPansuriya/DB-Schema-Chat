#!/bin/sh
# Setup after `git clone` on Mac or Linux. Safe to run again. Then start the app with ./run.command
# It installs no program. It makes .env if there is none, downloads the packages in Cargo.lock and builds the app.
cd "$(dirname "$0")" || exit 1

# Double-clicked (no arguments, a terminal): keep the window open at the end.
arguments=$#
trap 'status=$?; if [ "$arguments" -eq 0 ] && [ -t 0 ]; then printf "Press Enter to close. "; read -r _; fi; exit $status' EXIT

fail() {
    echo "Setup stopped: $1" >&2
    exit 1
}

missing=0

version=$(cargo --version 2>/dev/null | awk '{ print $2 }')
major=${version%%.*}
rest=${version#*.}
minor=${rest%%.*}
if [ -z "$version" ]; then
    echo "MISSING: Rust (cargo) 1.100 or later. Get it from https://www.rust-lang.org/tools/install"
    echo "         If you have just installed it, open a new terminal and run this again."
    missing=1
elif [ "$major" -lt 1 ] || { [ "$major" -eq 1 ] && [ "$minor" -lt 100 ]; }; then
    echo "MISSING: Rust 1.100 or later (found $version). Update with: rustup update stable"
    echo "         https://www.rust-lang.org/tools/install"
    missing=1
else
    echo "Found: cargo $version"
fi

# On a Mac, /usr/bin/cc exists even without the tools, so ask xcode-select.
if [ "$(uname -s)" = Darwin ]; then
    if ! xcode-select -p >/dev/null 2>&1; then
        echo "MISSING: the Xcode command line tools (C compiler). Install with: xcode-select --install"
        echo "         https://developer.apple.com/xcode/resources/"
        missing=1
    fi
elif ! command -v cc >/dev/null 2>&1; then
    echo "MISSING: a C compiler (cc). Install your system's compiler package (Debian, Ubuntu: build-essential)."
    echo "         https://gcc.gnu.org/install/"
    missing=1
fi

if ! command -v ollama >/dev/null 2>&1 && [ ! -d /Applications/Ollama.app ]; then
    echo "WARNING: Ollama was not found. The app starts without it, but the AI step needs it: https://ollama.com"
fi

[ "$missing" -eq 0 ] || fail "install what is marked MISSING, then run this again."

# .env: made from .env.example if absent. An existing value is never changed, and the key is never printed.
# A leading byte order mark is skipped, as the app skips it (LC_ALL=C: awk then matches it as bytes).
has_key() {
    LC_ALL=C awk 'NR == 1 { sub(/^\357\273\277/, "") }
         /^[ \t]*APP_MASTER_KEY[ \t]*=[ \t]*[^ \t\r]/ { found = 1 }
         END { exit !found }' .env
}

# Fills the first empty APP_MASTER_KEY line, else adds one. The key goes to awk in its environment, not its arguments.
add_key() {
    key=$(head -c 32 /dev/urandom | base64 | tr -d '\r\n')
    [ "${#key}" -eq 44 ] || fail "could not make a random key."
    filled=$(mktemp) || fail "could not make a temporary file."
    NEW_KEY=$key LC_ALL=C awk '
        { line = $0; if (NR == 1) sub(/^\357\273\277/, "", line) }
        !done && line ~ /^[ \t]*APP_MASTER_KEY[ \t]*=[ \t\r]*$/ { print "APP_MASTER_KEY=" ENVIRON["NEW_KEY"]; done = 1; next }
        { print }
        END { if (!done) print "APP_MASTER_KEY=" ENVIRON["NEW_KEY"] }
    ' .env >"$filled" && cat "$filled" >.env
    written=$?
    rm -f "$filled"
    [ "$written" -eq 0 ] || fail "could not write .env."
    chmod 600 .env || fail "could not protect .env."
}

if [ ! -f .env ]; then
    (umask 077 && cp .env.example .env) || fail "could not make .env from .env.example."
    echo "Created .env from .env.example."
fi
if has_key; then
    echo ".env already has APP_MASTER_KEY: left as it is."
else
    add_key
    echo "Added a new random APP_MASTER_KEY to .env (not shown). Keep .env: saved passwords cannot be read without it."
fi

echo "Downloading the packages once from crates.io: cargo fetch --locked"
cargo fetch --locked || fail "the download did not finish. Check the internet connection and run this again."
echo "Building the app. The first build takes some minutes."
cargo build --release --offline --locked -p dbsc-app || fail "the build failed. The reason is above."

echo
echo "Done. Start the app with ./run.command and open http://127.0.0.1:5080 (not localhost)."
echo "Tick \"I am new: create my account\", then pick the model in the AI step."
