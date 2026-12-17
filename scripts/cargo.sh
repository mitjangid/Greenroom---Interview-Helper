#!/usr/bin/env bash
# Run cargo with the local windows-gnu helper tools on PATH.
# Usage: scripts/cargo.sh test --workspace
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [ -d "$ROOT/tools/bin" ]; then
  export PATH="$ROOT/tools/bin:$PATH"
fi
exec cargo "$@"
