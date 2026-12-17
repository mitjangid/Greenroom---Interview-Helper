#!/usr/bin/env bash
# Static security and privacy checks for GreenRoom.
# Usage: scripts/security-check.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fail=0

check_absent() {
  local label="$1"
  local pattern="$2"
  if grep -rnE "$pattern" core/src app/src --include="*.rs" >/tmp/greenroom-sec-hits.txt 2>/dev/null; then
    echo "FAIL: $label"
    cat /tmp/greenroom-sec-hits.txt
    fail=1
  else
    echo "OK: $label"
  fi
}

# 1. No OS app-data folders or registry/keychain use.
check_absent "no OS app-data or keychain APIs" 'APPDATA|LOCALAPPDATA|Application Support|XDG_CONFIG|XDG_DATA|dirs::|directories::|keyring|winreg|registry::'

# 2. No analytics, telemetry, or crash reporting hosts.
check_absent "no telemetry or analytics hosts" 'google-analytics|googletagmanager|sentry\.io|mixpanel|segment\.io|amplitude|posthog|bugsnag|datadog'

# 3. No hidden window behavior.
check_absent "no hidden-window or taskbar-hiding calls" 'ShowWindow\(.*SW_HIDE|with_visible\(false\)|with_taskbar\(false\)|SetWindowLong.*WS_EX_TOOLWINDOW'

# 4. All file writes in core go through the data folder paths.
if grep -rnE 'fs::write\(|File::create\(' core/src app/src --include="*.rs" | grep -vE 'core/src/(config|export|logging|secrets|templates|paths|db)\.rs|#\[cfg\(test\)\]' >/tmp/greenroom-sec-writes.txt 2>/dev/null; then
  if [ -s /tmp/greenroom-sec-writes.txt ]; then
    echo "FAIL: file writes outside the data modules"
    cat /tmp/greenroom-sec-writes.txt
    fail=1
  fi
fi
echo "OK: file write locations checked"

# 5. Dependency audit (optional: needs cargo-audit).
if cargo audit --version >/dev/null 2>&1; then
  scripts/cargo.sh audit
else
  echo "SKIP: cargo-audit is not installed (run: cargo install cargo-audit)"
fi

rm -f /tmp/greenroom-sec-hits.txt /tmp/greenroom-sec-writes.txt
if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "Security checks passed."
