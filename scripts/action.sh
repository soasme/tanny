#!/usr/bin/env bash
# The GitHub Action's steps (action.yml).
#
#   scripts/action.sh check            tanny check, of the inputs
#   scripts/action.sh diff             check the pull request's base and head
#                                      with --json, and comment what
#                                      tanny diff names on the pull request
#   scripts/action.sh comment BASE HEAD
#                                      the comment of two check --json
#                                      reports; exits as tanny diff does
#
# The inputs are INPUT_PATHS, INPUT_ROOT, INPUT_MODEL, INPUT_WORKERS,
# INPUT_VERSION, INPUT_ARGS and INPUT_FAIL_ON_DIFF; diff reads BASE_SHA,
# PR_NUMBER, GITHUB_REPOSITORY and GH_TOKEN too. TANNY, a path, runs that
# tanny in place of the one uvx installs.
set -euo pipefail

MARKER='<!-- tanny-diff -->'

tanny() {
  if [ -n "${TANNY:-}" ]; then
    "$TANNY" "$@"
  elif [ -n "${INPUT_VERSION:-}" ]; then
    uvx --from "tanny==$INPUT_VERSION" tanny "$@"
  else
    uvx --from tanny tanny "$@"
  fi
}

# The arguments of tanny check, but for --json and --quiet: `args`.
check_args() {
  args=(--workers "${INPUT_WORKERS:-1}")
  local r m
  read -r -a roots <<< "${INPUT_ROOT:-}"
  for r in ${roots[@]+"${roots[@]}"}; do args+=(--root "$r"); done
  read -r -a models <<< "${INPUT_MODEL:-}"
  for m in ${models[@]+"${models[@]}"}; do args+=(--model "$m"); done
  read -r -a extra <<< "${INPUT_ARGS:-}"
  args+=(${extra[@]+"${extra[@]}"})
  read -r -a paths <<< "${INPUT_PATHS:-.}"
  args+=("${paths[@]}")
}

# A check --json report of the checkout here, whatever its verdicts.
report() {
  local plain=() a
  for a in "${args[@]}"; do
    [ "$a" = --json ] || [ "$a" = --quiet ] || [ "$a" = -q ] || plain+=("$a")
  done
  tanny check --json "${plain[@]}" > "$1" || [ $? -le 2 ]
}

# The comment of what `tanny diff BASE HEAD` names; its status.
comment() {
  local named status=0
  named=$(tanny diff "$1" "$2") || status=$?
  [ "$status" -le 1 ] || return "$status"
  echo "$MARKER"
  if [ "$status" -eq 0 ]; then
    echo "**Tanny** checks no less in this pull request than in its base."
  else
    echo "**Tanny** checks less in this pull request than in its base:"
    echo
    # a fence longer than any run of backticks in what is named, as a path
    # in the pull request may hold one: the text stays in the block
    local fence='```'
    while [[ "$named" == *"$fence"* ]]; do fence="$fence\`"; done
    echo "${fence}text"
    echo "$named"
    echo "$fence"
    echo
    echo "Each is a model that passed in the base and is checked less now: no longer checked or passing, a domain with fewer values, a new state constraint, symmetry or warning, lines of an action no reachable state runs, deadlock unchecked, or a clause dropped, edited or narrowed. Where it is meant, say why in the pull request."
  fi
  return "$status"
}

# The id of the comment posted before: the one with the marker.
posted() {
  gh api --paginate "repos/$GITHUB_REPOSITORY/issues/$PR_NUMBER/comments" \
    --jq ".[] | select(.body | startswith(\"$MARKER\")) | .id" | head -n 1
}

pull_request() {
  check_args
  local tmp id status=0
  tmp=$(mktemp -d)
  report "$tmp/head.json"
  git cat-file -e "$BASE_SHA^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$BASE_SHA"
  git worktree add -q --detach "$tmp/base" "$BASE_SHA"
  (cd "$tmp/base" && report "$tmp/base.json")
  git worktree remove --force "$tmp/base"
  comment "$tmp/base.json" "$tmp/head.json" > "$tmp/comment.md" || status=$?
  [ "$status" -le 1 ] || exit "$status"
  cat "$tmp/comment.md"
  # one comment, updated in place; where nothing is named and nothing was,
  # none. A token that cannot comment, as a fork's, is warned of.
  {
    id=$(posted)
    # a marked comment the token cannot edit, as one another user posted,
    # does not keep this one from being posted
    if [ -n "$id" ] && gh api -X PATCH "repos/$GITHUB_REPOSITORY/issues/comments/$id" -F body=@"$tmp/comment.md" > /dev/null; then
      :
    elif [ "$status" -eq 1 ]; then
      gh api -X POST "repos/$GITHUB_REPOSITORY/issues/$PR_NUMBER/comments" -F body=@"$tmp/comment.md" > /dev/null
    fi
  } || echo "::warning::tanny could not comment on the pull request: it needs pull-requests: write"
  if [ "$status" -eq 1 ] && [ "${INPUT_FAIL_ON_DIFF:-false}" = true ]; then
    exit 1
  fi
}

case "${1:-}" in
  check)
    check_args
    tanny check "${args[@]}"
    ;;
  diff) pull_request ;;
  comment) comment "$2" "$3" ;;
  *)
    echo "usage: $0 check | diff | comment BASE.json HEAD.json" >&2
    exit 2
    ;;
esac
