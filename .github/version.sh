#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The version of this build: one more than the last release, or what Cargo.toml says if that is higher.
# A commit that was released keeps its version.
set -euo pipefail
own=$(sed -n 's/^version = "\([0-9.]*\)"$/\1/p' Cargo.toml | head -n 1)
tags=$(gh api --paginate "repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v" --jq '.[] | "\(.object.sha) \(.ref | ltrimstr("refs/tags/v"))"')
had=$(awk -v c="$GITHUB_SHA" '$1 == c { print $2 }' <<<"$tags" | tail -n 1)
last=$(awk '$2 ~ /^[0-9]+\.[0-9]+\.[0-9]+$/ { print $2 }' <<<"$tags" | sort -V | tail -n 1)
if [ -n "$had" ]; then
  echo "$had"
elif [ -n "$last" ] && [ "$(printf '%s\n' "$own" "$last" | sort -V | tail -n 1)" = "$last" ]; then
  echo "${last%.*}.$((${last##*.} + 1))"
else
  echo "$own"
fi
