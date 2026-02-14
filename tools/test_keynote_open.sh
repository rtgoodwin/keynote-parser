#!/bin/bash
# Test if a .key file opens in Keynote without errors
# Usage: ./test_keynote_open.sh <file.key>

set -euo pipefail

KEY_FILE="$1"

if [[ ! -f "$KEY_FILE" ]]; then
    echo "ERROR: File not found: $KEY_FILE"
    exit 1
fi

# Kill existing Keynote
pkill -x Keynote >/dev/null 2>&1 || true
sleep 1

# Record start time
START=$(date -u +"%Y-%m-%d %H:%M:%S")

# Open file
open -a Keynote "$KEY_FILE"
sleep 8

# Check if Keynote is running
if pgrep -x Keynote >/dev/null; then
    RUNNING=1
else
    RUNNING=0
fi

# Check for error logs
ERRORS=$(/usr/bin/log show --style compact --start "$START" --predicate 'process == "Keynote" AND (eventMessage CONTAINS[c] "Import document error" OR eventMessage CONTAINS[c] "TSPersistence Code=7" OR eventMessage CONTAINS[c] "MissingObject" OR eventMessage CONTAINS[c] "was not unarchived")' 2>/dev/null | grep -v "^Timestamp" | head -5)

echo "=== Test Results ==="
echo "File: $KEY_FILE"
echo "Keynote running: $RUNNING"

if [[ -n "$ERRORS" ]]; then
    echo "ERRORS FOUND:"
    echo "$ERRORS"
    echo ""
    echo "RESULT: FAIL"
    exit 1
else
    if [[ "$RUNNING" == "1" ]]; then
        echo "No errors in log"
        echo ""
        echo "RESULT: PASS ✅"
        exit 0
    else
        echo "Keynote crashed"
        echo ""
        echo "RESULT: FAIL (crash)"
        exit 1
    fi
fi
