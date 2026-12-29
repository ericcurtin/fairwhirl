#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# publish.sh PACKAGES TREES: one release of these packages, for the commit that was tested. All or nothing.
# TREES has a folder for each package that cannot be cut into pieces itself, as it is installed.
set -euo pipefail
tag=v$FAIRWHIRL_VERSION
repo=$GITHUB_REPOSITORY
trees=$PWD/$2
updates=$PWD/target/release/updates
cd "$1"
want="fairwhirl-android.apk
fairwhirl-ios-simulator.zip
fairwhirl-ios-unsigned.ipa
fairwhirl-linux-arm64.AppImage
fairwhirl-linux-x86_64.AppImage
fairwhirl-macos-arm64.dmg
fairwhirl-windows-arm64-setup.exe
fairwhirl-windows-x86_64-setup.exe"
diff <(echo "$want") <(LC_ALL=C ls) || { echo "::error::The set of packages is not complete"; exit 1; }

# A rerun never makes a second release and never puts an old commit in front of a newer one.
case $(gh release view "$tag" --json isDraft --jq .isDraft 2>/dev/null || true) in
  false)
    [ "$(gh api "repos/$repo/commits/$tag" --jq .sha)" = "$GITHUB_SHA" ] || { echo "::error::$tag is another commit"; exit 1; }
    echo "::notice::$tag is published already"
    exit 0
    ;;
  true) gh release delete "$tag" --yes ;;
esac
last=
if last=$(gh api "repos/$repo/releases/latest" --jq .tag_name 2>/dev/null); then
  way=$(gh api "repos/$repo/compare/$last...$GITHUB_SHA" --jq .status)
  [ "$way" = ahead ] || { echo "::notice::$last is newer than this commit"; exit 0; }
fi

sha256sum -- fairwhirl-* >SHA256SUMS.txt

# What the game needs to update itself. Pieces that an older release has are only referred to.
old=$(mktemp -d) new=$(mktemp -d)
if [ -n "$last" ] && gh release view "$last" --json assets --jq '.assets[].name' | grep -qx update.txt; then
  gh release download "$last" --dir "$old" --pattern update.txt --pattern 'fairwhirl-*.xz'
  echo "before=$last" >>"${GITHUB_OUTPUT:-/dev/null}"
fi
"$updates" "$FAIRWHIRL_VERSION" "$old" "$new" \
  android-arm64=fairwhirl-android.apk \
  linux-arm64=fairwhirl-linux-arm64.AppImage \
  linux-x86_64=fairwhirl-linux-x86_64.AppImage \
  "macos-arm64=$trees/tree-macos-ios" \
  "windows-arm64=$trees/tree-windows-arm64" \
  "windows-x86_64=$trees/tree-windows-x86_64"
"$GITHUB_WORKSPACE/.github/courses.sh" "$updates"
unset FAIRWHIRL_UPDATE_KEY
# Every piece must be where the lists say. Nobody may delete a release that is still in use.
xz -dc "$new"/fairwhirl-*.xz | jq -r '(.blocks[], .patches[]?) | "\(.release) \(.at + .bytes)"' |
  awk '$2 > m[$1] { m[$1] = $2 } END { for (r in m) print r, m[r] }' |
  while read -r r end; do
    if [ "$r" = "$FAIRWHIRL_VERSION" ]; then
      size=$(stat -c %s "$new/fairwhirl-pieces.bin")
    else
      size=$(gh api "repos/$repo/releases/tags/v$r" \
        --jq '.assets[] | select(.name == "fairwhirl-pieces.bin" and .state == "uploaded") | .size' || true)
    fi
    [ "${size:-0}" -ge "$end" ] || { echo "::error::The pieces of v$r are missing"; exit 1; }
  done
mv "$new"/* .
notes=$(mktemp)
sed "s/VERSION/$FAIRWHIRL_VERSION/g" "$GITHUB_WORKSPACE/.github/release-notes.md" >"$notes"
gh release create "$tag" --draft --target "$GITHUB_SHA" --title "Fairwhirl $FAIRWHIRL_VERSION" --notes-file "$notes" -- *

# What arrived must be what was built.
gh api "repos/$repo/releases?per_page=30" --jq ".[] | select(.tag_name == \"$tag\") | .assets[] | select(.state == \"uploaded\") | \"\(.digest | ltrimstr(\"sha256:\"))  \(.name)\"" |
  LC_ALL=C sort -k 2 >"$notes"
diff <(sha256sum -- * | LC_ALL=C sort -k 2) "$notes" || { echo "::error::The draft is not complete"; exit 1; }
gh release edit "$tag" --draft=false --prerelease=false --latest
gh release view "$tag" --json url --jq .url
