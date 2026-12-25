#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Starts the packaged program once, without a window. A Mac cannot start the iOS ones.
set -euo pipefail
exe=$(find out/fairwhirl-* -type f -not -path '*-ios-*' \( -name fairwhirl -o -name fairwhirl.exe \) | head -n 1)
"$exe" --help | tee help.txt
grep -q -- --demo help.txt
