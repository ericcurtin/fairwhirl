#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Starts the packaged program once, without a window.
set -euo pipefail
exe=$(find out/fairwhirl-* -type f \( -name fairwhirl -o -name fairwhirl.exe \) | head -n 1)
"$exe" --help | tee help.txt
grep -q -- --demo help.txt
