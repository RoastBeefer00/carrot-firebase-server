#!/usr/bin/env bash
# The server the requests are recorded from: a built binary named by CARROT_BIN,
# with the test settings.
set -euo pipefail
. "$(dirname "$0")/env.sh"
exec "${CARROT_BIN:?path to the carrot binary}"
