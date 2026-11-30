#!/usr/bin/env bash
# Contrôles propres au projet, appelés par tools/run-checks.sh (hooks), make check et tools/ci-local.sh.
#   tools/extra-checks.sh "<liste des fichiers modifiés, un par ligne>"   (hooks : seulement ce qui est concerné)
#   tools/extra-checks.sh --full                                        (CI locale / make check : tout)
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

arg="${1:-}"
has() { [ "$arg" = "--full" ] || printf '%s\n' "$arg" | grep -qE "$1"; }

# Types TypeScript générés depuis Rust (ADR 0016, ticket #35).
# cargo test régénère ; on refuse tout écart du worktree ou fichier non suivi sous generated/
# (sur un arbre propre = critère « git status --porcelain … non vide » de l'ADR).
if has '^(apps/desktop/|\.cargo/|tools/extra-checks\.sh)'; then
  echo "contrôles : types TypeScript générés (ts-rs)"
  cargo test -p breathly-desktop --locked
  generated="apps/desktop/ui/src/lib/generated"
  if ! git diff --quiet -- "$generated" \
    || [ -n "$(git ls-files --others --exclude-standard -- "$generated")" ]; then
    echo "types générés obsolètes sous ${generated} :" >&2
    echo "  régénérer avec « cargo test -p breathly-desktop --locked », puis committer." >&2
    git status --porcelain -- "$generated" >&2
    exit 1
  fi
fi

exit 0
