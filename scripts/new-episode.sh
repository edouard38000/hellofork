#!/usr/bin/env bash
# Spin up a new "Can I vibe code it?" episode repo from this template.
#
#   scripts/new-episode.sh <app-slug> [--name "Display Name"] [--dry-run]
#
# Creates edouard38000/civci-<app-slug> (private) from the template, clones it into ~/code/, creates the five triage
# labels (labels don't copy from templates), fills the <owner>/<repo> and <App> placeholders, commits and pushes that,
# runs pnpm install, and prints the next steps. --dry-run prints every command without running any.
set -euo pipefail

OWNER="edouard38000"
TEMPLATE="$OWNER/can-i-vibe-code-it-template"

usage() { echo "usage: $0 <app-slug> [--name \"Display Name\"] [--dry-run]" >&2; exit 1; }

SLUG="" NAME="" DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY=1 ;;
    --name) shift; [ $# -gt 0 ] || usage; NAME="$1" ;;
    -h|--help) usage ;;
    -*) echo "unknown flag: $1" >&2; usage ;;
    *) [ -z "$SLUG" ] || usage; SLUG="$1" ;;
  esac
  shift
done
[ -n "$SLUG" ] || usage
[[ "$SLUG" =~ ^[a-z0-9][a-z0-9-]*$ ]] || { echo "slug must be lowercase letters, digits and dashes: $SLUG" >&2; exit 1; }
# Default display name: the slug with dashes as spaces and each word capitalised (tinder -> Tinder).
if [ -z "$NAME" ]; then
  NAME="$(echo "$SLUG" | tr '-' ' ' | awk '{for(i=1;i<=NF;i++) $i=toupper(substr($i,1,1)) substr($i,2)} 1')"
fi

REPO="$OWNER/civci-$SLUG"
DIR="$HOME/code/civci-$SLUG"

# pnpm may only be reachable through corepack.
if command -v pnpm >/dev/null 2>&1 && pnpm --version >/dev/null 2>&1; then PNPM=(pnpm); else PNPM=(corepack pnpm); fi

run() {
  printf '+'; printf ' %q' "$@"; printf '\n'
  [ "$DRY" -eq 1 ] || "$@"
}

if [ "$DRY" -eq 0 ] && [ -e "$DIR" ]; then
  echo "$DIR already exists; pick another slug or remove it first." >&2
  exit 1
fi

[ "$DRY" -eq 1 ] && echo "# dry run: nothing below is executed"

# 1. Private repo from the template, cloned into ~/code/.
run cd "$HOME/code"
cd "$HOME/code" 2>/dev/null || true
run gh repo create "$REPO" --private --template "$TEMPLATE" --clone
# GitHub fills a template repo asynchronously; wait for main before working in the clone.
if [ "$DRY" -eq 1 ]; then
  echo "+ (wait until $REPO has a main branch, then git pull in $DIR)"
else
  for _ in $(seq 1 30); do
    gh api "repos/$REPO/branches/main" >/dev/null 2>&1 && break
    sleep 2
  done
  git -C "$DIR" pull --quiet origin main 2>/dev/null || git -C "$DIR" fetch --quiet origin main
  git -C "$DIR" checkout --quiet main 2>/dev/null || git -C "$DIR" checkout --quiet -b main origin/main
fi

# 2. The five triage labels (docs/agents/triage-labels.md).
run gh label create needs-triage    --repo "$REPO" --force --color fbca04 --description "Maintainer needs to evaluate this issue"
run gh label create needs-info      --repo "$REPO" --force --color d4c5f9 --description "Waiting on reporter for more information"
run gh label create ready-for-agent --repo "$REPO" --force --color 0e8a16 --description "Fully specified, ready for an AFK agent"
run gh label create ready-for-human --repo "$REPO" --force --color 1d76db --description "Requires human implementation"
run gh label create wontfix         --repo "$REPO" --force --color ffffff --description "Will not be actioned"

# 3. Fill the placeholders and push them to main.
FILES=(AGENTS.md GLOSSARY.md docs/STATUS.md docs/BUILD-ON-TOP.md docs/agents/issue-tracker.md)
run cd "$DIR"
[ "$DRY" -eq 1 ] || cd "$DIR"
run env CIVCI_REPO="$REPO" CIVCI_NAME="$NAME" \
  perl -pi -e 's#<owner>/<repo>#$ENV{CIVCI_REPO}#g; s#<App>#$ENV{CIVCI_NAME}#g' "${FILES[@]}"
run git add -A
run git commit --quiet -m "Episode setup: $NAME ($REPO)"
run git push --quiet origin main

# 4. Dependencies.
run "${PNPM[@]}" install

cat <<NEXT

Episode repo ready: https://github.com/$REPO  (local: $DIR)

Next steps:
  Phase 1, Research (30 min):
  1. Start the clock: note the start time; research ends at +30 min.
  2. Open the orchestrator Claude Code session in $DIR and put its id and the times in docs/STATUS.md.
  3. Research how $NAME works and its core flow; per outside service (one adapter each): the real API, its
     test/sandbox mode, free tier and costs, the account needed. Notes in docs/research/; accounts and keys to
     create on docs/STATUS.md. Then /grill-with-docs on the core flow and /to-spec.
  Phase 2, Build (no fixed limit):
  4. /to-tickets (5-10 tickets): ticket 1 = freeze src/contract.ts with every adapter interface; one ticket per
     adapter (real, test mode); last ticket = "Guide: fill docs/BUILD-ON-TOP.md and the README for open source".
     Test keys go in .env (cp .env.example .env), never committed.
  5. One Claude Code agent per ticket, each in its own worktree; ticket 1 first, the rest once it merges.
  6. Merge PRs as they land: gh pr merge <n> --squash
  7. Demo, in test mode: ${PNPM[*]} dev
  After the video: open-source it (README.md, "After the video").
NEXT
