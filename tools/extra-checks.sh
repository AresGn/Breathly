#!/usr/bin/env bash
# Contrôles propres au projet, appelés par tools/run-checks.sh (hooks), make check, tools/ci-local.sh et la CI.
#   tools/extra-checks.sh "<liste des fichiers modifiés, un par ligne>"   (hooks : seulement ce qui est concerné)
#   tools/extra-checks.sh --full                                        (CI / make check : tout)
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

arg="${1:-}"
has() { [ "$arg" = "--full" ] || printf '%s\n' "$arg" | grep -qE "$1"; }

# Types TypeScript générés depuis Rust (ADR 0016, ticket #35).
# Exporte dans un dossier temporaire et compare à l'arbre versionné sans jamais le modifier.
if has '^(apps/desktop/|crates/|Cargo\.toml$|Cargo\.lock$|\.cargo/|tools/extra-checks\.sh|Makefile)'; then
  echo "contrôles : types TypeScript générés (ts-rs)"
  tmpdir="$(mktemp -d)"
  trap 'rm -rf "$tmpdir"' EXIT
  TS_RS_EXPORT_DIR="$tmpdir" cargo test -p breathly-desktop --locked export_bindings
  generated="apps/desktop/ui/src/lib/generated"
  if ! diff -ruN "$generated" "$tmpdir"; then
    echo "types générés obsolètes sous ${generated} :" >&2
    echo "  régénérer avec « make gen-types », puis committer." >&2
    exit 1
  fi
fi

exit 0
