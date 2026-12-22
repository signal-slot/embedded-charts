#!/usr/bin/env bash
# Make only the GIF animations of the documentation, unattended and without a
# screen. See scripts/generate_assets.sh, which does the work: GIF capture is
# implemented in examples/common/capture.rs, and a new animation is a new row
# there.
#
# Usage: scripts/capture_gifs.sh [<output-dir>]   (default: docs/assets)
set -euo pipefail

exec "$(dirname "${BASH_SOURCE[0]}")/generate_assets.sh" --gifs-only "$@"
