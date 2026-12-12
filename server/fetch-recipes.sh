#!/bin/sh
# Downloads recipe files from the GitHub releases into recipes/ and checks them against recipes.sha256.
#   ./fetch-recipes.sh            every version listed in recipes.sha256
#   ./fetch-recipes.sh 2.9.2 ...  only these versions
# Files already in recipes/ with the right checksum are kept. Needs curl, xz and sha256sum.
set -eu
cd "$(dirname "$0")"
RELEASES=${RECIPE_RELEASES:-https://github.com/Vlamonster/pattern-optimizer/releases/download}
mkdir -p recipes

versions=$*
[ -n "$versions" ] || versions=$(awk '{ sub(/^\*?recipes-/, "", $2); sub(/\.json$/, "", $2); print $2 }' recipes.sha256)

for version in $versions; do
    file=recipes-$version.json
    expected=$(awk -v file="$file" '{ sub(/^\*/, "", $2) } $2 == file { print $1 }' recipes.sha256)
    if [ -z "$expected" ]; then
        echo "$version: not in recipes.sha256" >&2
        exit 1
    fi
    if [ -f "recipes/$file" ] && [ "$(sha256sum "recipes/$file" | cut -d' ' -f1)" = "$expected" ]; then
        echo "$version: up to date"
        continue
    fi
    echo "$version: downloading"
    url=$RELEASES/recipes-$version/$file.xz
    if ! curl -fsSL -o "recipes/$file.xz" "$url"; then
        rm -f "recipes/$file.xz"
        echo "$version: could not download $url" >&2
        exit 1
    fi
    xz -d -c "recipes/$file.xz" > "recipes/$file.part"
    rm -f "recipes/$file.xz"
    actual=$(sha256sum "recipes/$file.part" | cut -d' ' -f1)
    if [ "$actual" != "$expected" ]; then
        rm -f "recipes/$file.part"
        echo "$version: checksum mismatch (got $actual)" >&2
        exit 1
    fi
    mv "recipes/$file.part" "recipes/$file"
done
