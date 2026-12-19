# SPDX-License-Identifier: GPL-3.0-only
# The repository's checks in one go (AGENTS.md, Phase 0). CI (.github/workflows/ci.yml) runs the
# default set; the SDK's tests and builds are jobs of their own.
#   private data   no line matching .local/private-patterns (local, never committed: one
#                  extended regex per line, e.g. test credentials) in the tracked files, or with
#                  --staged in what is about to be committed
#   logging        scripts/check-logging.py: no tokens, e-mails, track titles or keys in logs
#   format         cargo fmt --check
#   lints, tests   cargo clippy (no warnings) and cargo test
#   build          cargo build --locked --release (the Cargo.lock is current)
#   UI and core    scripts/check-qml.py: the commands the UI sends against the core's, QML
#                  imports against the Jolla Store's list
#   notices        THIRD-PARTY-NOTICES.txt is current (scripts/make-notices.py)
#   texts          how many texts await the translation step (scripts/check-qml.py --texts);
#                  with --release a failure: a release has them all
#   advisories     cargo audit, if installed
# --quick: private data, logging and format only (the pre-commit hook, scripts/hooks).
set -eu
cd "$(dirname "$0")/.."
quick=false
staged=false
release=false
for arg in "$@"; do
    case $arg in
        --quick) quick=true ;;
        --staged) staged=true ;;
        --release) release=true ;;
        *) echo "usage: $0 [--quick] [--staged] [--release]" >&2; exit 2 ;;
    esac
done
export PATH="$HOME/.cargo/bin:$PATH"
failed=0
step() { printf '== %s\n' "$1"; }
fail() { echo "FAILED: $1" >&2; failed=1; }
# Runs a command quietly; its output only if it fails.
quiet() {
    what=$1
    shift
    out=$(mktemp)
    if ! "$@" >"$out" 2>&1; then
        tail -n 80 "$out"
        fail "$what"
    fi
    rm -f "$out"
}

step "private data"
patterns=.local/private-patterns
if [ -s "$patterns" ]; then
    # Where, never what: the match itself is what must not be shown around.
    if $staged; then
        found=$(git diff --cached --name-only --diff-filter=ACMR -z \
            | xargs -0 -r -I{} sh -c 'git show ":$1" | grep -q -I -E -f "$2" && echo "$1"' _ {} "$patterns" || true)
    else
        found=$(git grep -l -I -E -f "$patterns" -- . ':!third_party' || true)
    fi
    if [ -n "$found" ]; then
        echo "$found" >&2
        fail "private data (patterns in $patterns)"
    fi
else
    echo "no $patterns: skipped (see the comment at the top of this script)"
fi

step "logging"
python3 scripts/check-logging.py || fail "logging"

step "format"
cargo fmt -p spotime-core -- --check >/dev/null || fail "format (cargo fmt -p spotime-core)"

if $quick; then
    [ $failed -eq 0 ] && echo "OK" || exit 1
    exit 0
fi

step "clippy"
cargo clippy -q -p spotime-core --all-targets -- -D warnings || fail "clippy"

step "tests"
log=$(mktemp)
if cargo test -q -p spotime-core >"$log" 2>&1; then
    grep -E "^test result" "$log" || true
else
    # The failures and their output.
    grep -E -A15 "^failures:|panicked|^error" "$log" | head -80
    fail "tests"
fi
rm -f "$log"

step "build"
quiet "cargo build (release)" cargo build -q --locked --release

step "UI and core"
python3 -I scripts/check-qml.py || fail "UI and core (scripts/check-qml.py)"

step "licence notices"
# THIRD-PARTY-NOTICES.txt lists every crate in Cargo.lock that the app links.
python3 -I scripts/make-notices.py --check || fail "licence notices (python3 -I scripts/make-notices.py)"

step "texts"
missing=$(python3 -I scripts/check-qml.py --texts | wc -l)
if [ "$missing" -eq 0 ]; then
    echo "all in translations/"
elif $release; then
    python3 -I scripts/check-qml.py --texts | head -40
    fail "texts (scripts/check-qml.py --texts; scripts/update-translations.sh, then the translations)"
else
    echo "$missing entries await the translation step (scripts/check-qml.py --texts)"
fi

step "advisories"
# The one accepted finding (rsa's Marvin attack, see audit.toml) is named here: cargo-audit 0.22
# doesn't read audit.toml's ignore list on its own.
if command -v cargo-audit >/dev/null 2>&1; then
    cargo audit -q --ignore RUSTSEC-2023-0071 || fail "cargo audit"
else
    echo "cargo-audit not installed: skipped"
fi

[ $failed -eq 0 ] && echo "OK" || exit 1
