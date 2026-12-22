# Galivelop Marketplace: app de escritorio

Workspace Rust (Freya `=0.5.4`) con dos crates: `nucleo` (`gvmk-nucleo`, lógica sin interfaz) y `app` (`gvmk`, binario
`galivelop-marketplace`). El diseño está en `docs/design/marketplace.md`, «App de escritorio (MK15)».

Todo va por `cargo.sh`, que usa `cargo` del sistema si hay compilador de C y, si no, el contenedor distrobox
`gvterm-dev` (con Rust y las bibliotecas de Freya):

```sh
bash desktop/cargo.sh run -p gvmk          # abre la ventana
bash desktop/cargo.sh test --workspace
bash desktop/cargo.sh clippy --workspace --all-targets -- -D warnings
bash desktop/cargo.sh fmt --all --check
GVMK_VENTANA=1 bash desktop/cargo.sh test -p gvmk --test ventana   # ventana de verdad (necesita pantalla)
```

Los iconos de `app/iconos/` salen de `public/brand/gvmk.svg` con `python3 scripts/desktop_icons.py` (necesita
`rsvg-convert`).
