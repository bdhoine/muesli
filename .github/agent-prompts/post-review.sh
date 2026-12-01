#!/usr/bin/env bash
# Posts a pull request review with inline comments, for the review agent.
# Usage: post-review.sh <pr-number> <review.json>
# The JSON is {"body": "...", "comments": [{"path": "...", "line": 12, "body": "..."}]}.
set -euo pipefail

pr="${1:?pull request number}"
file="${2:?review json file}"
[[ "$pr" =~ ^[0-9]+$ ]] || { echo "pull request number must be a number" >&2; exit 2; }

jq -e '(.body | type == "string") and (.comments | type == "array") and (.comments | length > 0)
  and all(.comments[]; (.path | type == "string") and (.line | type == "number") and (.body | type == "string"))' "$file" >/dev/null \
  || { echo "invalid review json: needs body and at least one comment with path, line, body" >&2; exit 2; }

jq '{event: "COMMENT", body: .body, comments: [.comments[] | {path, line, side: "RIGHT", body}]}' "$file" \
  | gh api "repos/${GITHUB_REPOSITORY:?}/pulls/${pr}/reviews" --method POST --input - --jq '.html_url'
