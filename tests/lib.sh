# Shared by the test scripts: `pass` and `fail` print a verdict, and a script ends with `exit $FAILED`.
FAILED=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; FAILED=1; }
