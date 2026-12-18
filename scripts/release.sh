#!/usr/bin/env bash
# Gera o instalador e publica uma Release no GitHub.
# Uso: scripts/release.sh 0.2.0
set -euo pipefail

VERSION="${1:?Uso: scripts/release.sh <versão>  (ex.: 0.2.0)}"
VERSION="${VERSION#v}"
cd "$(dirname "$0")/.."

CARGO_VERSION=$(grep -m1 '^version' Cargo.toml | sed 's/.*"\(.*\)".*/\1/')
if [ "$CARGO_VERSION" != "$VERSION" ]; then
  echo "A versão do Cargo.toml ($CARGO_VERSION) é diferente de $VERSION." >&2
  echo "Atualize o Cargo.toml, faça commit e rode de novo." >&2
  exit 1
fi
if [ -n "$(git status --porcelain)" ]; then
  echo "Há alterações não commitadas. Faça commit antes de publicar." >&2
  exit 1
fi

cargo test --quiet
cargo build --release --target x86_64-pc-windows-gnu
(cd installer && makensis -V1 -DVERSION="$VERSION" vray-fila.nsi)

INSTALLER="dist/Instalador-VRayFila.exe"
ls -la "$INSTALLER"
read -r -p "Publicar a release v$VERSION no GitHub com este instalador? [s/N] " ans
[ "$ans" = "s" ] || { echo "Cancelado."; exit 0; }

git tag "v$VERSION"
git push origin "v$VERSION"
gh release create "v$VERSION" "$INSTALLER" --title "v$VERSION" --generate-notes
echo "Release v$VERSION publicada."
