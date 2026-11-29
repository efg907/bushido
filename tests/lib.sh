# shellcheck shell=bash
# Shared by the test scripts: `pass` and `fail` print a verdict, and a script ends with `finish`.
FAILED=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; FAILED=1; }
finish() { exit "$FAILED"; }
