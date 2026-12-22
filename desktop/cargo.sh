#!/usr/bin/env bash
# Corre `cargo` sobre el workspace de desktop/. Con compilador de C y cargo en la máquina, directamente; si no,
# dentro del contenedor distrobox `gvterm-dev` (comparte la carpeta personal). Uso: bash desktop/cargo.sh test
set -euo pipefail

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$dir"

# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

if command -v cc >/dev/null 2>&1 && command -v cargo >/dev/null 2>&1; then
  exec cargo "$@"
elif command -v distrobox >/dev/null 2>&1; then
  # La salida se guarda antes de buscar: con `pipefail`, `grep -q` cerrando la tubería daría SIGPIPE (141) en falso.
  contenedores="$(distrobox list --no-color 2>/dev/null || true)"
  if ! grep -qE '(^|[| ])gvterm-dev( |$)' <<<"$contenedores"; then
    echo "cargo.sh: no existe el contenedor distrobox gvterm-dev." >&2
    echo "Créalo con: distrobox create --yes --name gvterm-dev --image archlinux:latest (y dentro: sudo pacman -S base-devel rustup pkgconf fontconfig freetype2 libxkbcommon wayland libx11 libxcursor libxi libxrandr libglvnd mesa, que la app necesita para compilar y abrir la ventana)." >&2
    exit 1
  fi
  exec distrobox enter gvterm-dev -- sh -c '. "$HOME/.cargo/env"; cd "$1"; shift; exec cargo "$@"' sh "$dir" "$@"
else
  echo "cargo.sh: falta un compilador de C (cc) con cargo, o distrobox con el contenedor gvterm-dev." >&2
  echo "Instala build-essential y rustup (https://rustup.rs), o crea el contenedor gvterm-dev." >&2
  exit 1
fi
