#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# courses.sh UPDATES: gives out the list of courses, signed, if courses.json has changed. UPDATES is
# the program that signs. The courses themselves are in the release `courses` before that.
set -euo pipefail
repo=$GITHUB_REPOSITORY
list=$GITHUB_WORKSPACE/courses.json
stop() { echo "::error::$1"; exit 1; }

# Players look for updates in the latest release.
[ "$(gh api "repos/$repo/releases/latest" --jq .tag_name 2>/dev/null || true)" != courses ] ||
  stop "The release courses is marked as the latest one: gh release edit courses --prerelease --latest=false"
[ -f "$list" ] || exit 0

there=$(gh api "repos/$repo/releases/tags/courses" \
  --jq '.assets[] | select(.state == "uploaded") | "\(.name) \(.size) \(.digest)"') || stop "There is no release courses"
work=$(mktemp -d)
if grep -q '^courses\.txt ' <<<"$there"; then
  gh release download courses --repo "$repo" --pattern courses.txt --output "$work/old.txt"
  tail -n +2 "$work/old.txt" >"$work/old.json"
  if cmp -s "$work/old.json" "$list"; then
    echo "The list of courses is the same"
    exit 0
  fi
  [ "$(jq .number "$list")" -gt "$(jq .number "$work/old.json")" ] || stop "The number in courses.json has to go up"
fi
jq -r '.courses[] | "\(.id)-\(.version).fwcourse \(.bytes) sha256:\(.sha256)",
  "\(.id)-\(.version)-phone.fwcourse \(.phone.bytes) sha256:\(.phone.sha256)"' "$list" >"$work/want"
while read -r course; do
  grep -qxF "$course" <<<"$there" || stop "Not in the release courses: $course"
done <"$work/want"
"$1" courses "$list" "$work/courses.txt"
# The last thing: until here everybody has the old list.
gh release upload courses "$work/courses.txt" --repo "$repo" --clobber
