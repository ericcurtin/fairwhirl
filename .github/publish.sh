#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# publish.sh FOLDER: one release of the packages in FOLDER, for the commit that was tested. All or nothing.
set -euo pipefail
tag=v$FAIRWHIRL_VERSION
repo=$GITHUB_REPOSITORY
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
  false) echo "::notice::$tag is published already"; exit 0 ;;
  true) gh release delete "$tag" --yes ;;
esac
if last=$(gh api "repos/$repo/releases/latest" --jq .tag_name 2>/dev/null); then
  way=$(gh api "repos/$repo/compare/$last...$GITHUB_SHA" --jq .status)
  [ "$way" = ahead ] || { echo "::notice::$last is newer than this commit"; exit 0; }
fi

sha256sum -- fairwhirl-* >SHA256SUMS.txt
notes=$(mktemp)
sed "s/VERSION/$FAIRWHIRL_VERSION/g" "$GITHUB_WORKSPACE/.github/release-notes.md" >"$notes"
gh release create "$tag" --draft --target "$GITHUB_SHA" --title "Fairwhirl $FAIRWHIRL_VERSION" --notes-file "$notes" -- *

# What arrived must be what was built.
gh api "repos/$repo/releases?per_page=30" --jq ".[] | select(.tag_name == \"$tag\") | .assets[] | select(.state == \"uploaded\") | \"\(.digest | ltrimstr(\"sha256:\"))  \(.name)\"" |
  LC_ALL=C sort -k 2 >"$notes"
diff <(sha256sum -- * | LC_ALL=C sort -k 2) "$notes" || { echo "::error::The draft is not complete"; exit 1; }
gh release edit "$tag" --draft=false --prerelease=false --latest
gh release view "$tag" --json url --jq .url
