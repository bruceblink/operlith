#!/usr/bin/env bash
set -euo pipefail

# Verify GitHub REST release metadata against the exact local bytes to publish.
# This is metadata verification, not independent download or code signing.
json="${1:?release JSON path required}"
tag="${2:?tag required}"
draft="${3:?draft boolean required}"
shift 3
[[ "$draft" == true || "$draft" == false ]]
[[ $# -ge 6 ]]
prerelease=false
[[ "$tag" != *-* ]] || prerelease=true

jq -e --arg tag "$tag" --argjson draft "$draft" --argjson pre "$prerelease" \
    --argjson count "$#" '
    .tag_name == $tag and .draft == $draft and .prerelease == $pre and
    (if $draft then .published_at == null else (.published_at | type == "string" and length > 0) end) and
    (.assets | length == $count and all(.[]; .state == "uploaded"))
' "$json" >/dev/null

for asset in "$@"; do
    [[ -f "$asset" ]]
    name=$(basename "$asset")
    read -r hash _ < <(shasum -a 256 "$asset")
    size=$(wc -c < "$asset" | tr -d '[:space:]')
    [[ "$size" -gt 0 ]]
    jq -e --arg name "$name" --arg digest "sha256:$hash" --argjson size "$size" '
        [.assets[] | select(.name == $name)] |
        length == 1 and .[0].digest == $digest and .[0].size == $size
    ' "$json" >/dev/null || {
        echo "GitHub asset metadata mismatch: $name" >&2
        exit 1
    }
done
printf 'Verified GitHub Release asset metadata for %s (draft=%s).\n' "$tag" "$draft"
