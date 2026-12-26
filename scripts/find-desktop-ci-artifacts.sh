#!/usr/bin/env bash
set -euo pipefail

pre_tag=false
if [[ "${1:-}" == --pre-tag ]]; then
    pre_tag=true
    shift
fi
tag="${1:?release tag required}"
shift
if [[ "$pre_tag" == true ]]; then
    commit="${1:?full main commit SHA required}"
    shift
fi
repository="${1:?repository required}"
output="${2:?GitHub Actions output path required}"

if [[ ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([+-][0-9A-Za-z.+-]+)?$ ]]; then
    echo "Invalid version tag: $tag" >&2
    exit 1
fi
if [[ "$pre_tag" == true ]]; then
    [[ "$commit" =~ ^[0-9a-f]{40}$ ]]
    if [[ -e "$output" ]]; then
        echo "Use a fresh pre-tag evidence path: $output" >&2
        exit 1
    fi
    remote_main=$(gh api "repos/$repository/git/ref/heads/main" --jq '.object.sha')
    if [[ "$commit" != "$remote_main" ]]; then
        echo "Release preparation commit is not remote main HEAD." >&2
        exit 1
    fi
    version=$(git show "$commit:Cargo.toml" | awk '
        /^\[workspace\.package\]$/ { in_workspace=1; next }
        /^\[/ { in_workspace=0 }
        in_workspace && /^[[:space:]]*version[[:space:]]*=/ {
            split($0, parts, "\""); print parts[2]
        }')
    if [[ "$tag" != "v$version" ]]; then
        echo "Tag $tag does not match workspace version $version." >&2
        exit 1
    fi
    remote_tags=$(gh api "repos/$repository/git/matching-refs/tags/$tag")
    if ! jq -e --arg ref "refs/tags/$tag" 'type == "array" and all(.[]; .ref != $ref)' <<<"$remote_tags" >/dev/null; then
        echo "Remote tag already exists or could not be validated: $tag." >&2
        exit 1
    fi
    release_tags=$(gh api --paginate "repos/$repository/releases?per_page=100" --jq '.[].tag_name')
    if grep -Fxq -- "$tag" <<<"$release_tags"; then
        echo "A Release already exists for $tag." >&2
        exit 1
    fi
else
    if [[ "$(git cat-file -t "refs/tags/$tag")" != tag ]]; then
        echo "Release requires an annotated version tag: $tag" >&2
        exit 1
    fi
    commit=$(git rev-parse "refs/tags/$tag^{commit}")
fi

# Only the repository's successful main runs can supply release packages.
run_ids=$(gh api --method GET "repos/$repository/actions/workflows/desktop-ci.yml/runs" \
    -f branch=main -f head_sha="$commit" -f status=success -F per_page=100 --paginate |
    jq -r --arg commit "$commit" --arg repository "$repository" '
        .workflow_runs[] |
        select(.head_sha == $commit and .head_branch == "main"
            and .head_repository.full_name == $repository
            and .conclusion == "success"
            and (.event == "push" or .event == "workflow_dispatch")) | .id')
expected=$(jq -nc --arg sha "$commit" '["linux", "macos", "windows"] |
    map("operlith-" + . + "-" + $sha)')

while IFS= read -r run_id; do
    [[ -n "$run_id" ]] || continue
    artifacts=$(gh api "repos/$repository/actions/runs/$run_id/artifacts")
    if jq -e --argjson expected "$expected" '
        [.artifacts[] | select(.expired == false and .size_in_bytes > 0) | .name] as $available |
        all($expected[]; . as $name | any($available[]; . == $name))
    ' <<<"$artifacts" >/dev/null; then
        if [[ "$pre_tag" == true ]]; then
            remote_main=$(gh api "repos/$repository/git/ref/heads/main" --jq '.object.sha')
            [[ "$remote_main" == "$commit" ]] || {
                echo "Remote main changed during pre-tag validation." >&2
                exit 1
            }
        fi
        printf 'run_id=%s\ncommit=%s\n' "$run_id" "$commit" >>"$output"
        printf 'Using Desktop CI run %s for %s (%s).\n' "$run_id" "$tag" "$commit"
        exit 0
    fi
done <<<"$run_ids"

echo "No successful Desktop CI run has all three packages for $commit." >&2
echo "Rerun the packaging-enabled Desktop CI for this exact main commit, or dispatch Desktop CI on main with build_packages=true if it is still HEAD; do not create a new tag before success." >&2
exit 1
