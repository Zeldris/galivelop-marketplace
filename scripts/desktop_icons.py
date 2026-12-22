#!/usr/bin/env python3
"""Genera los iconos de la app de escritorio desde public/brand/gvmk.svg: PNG (32, 64, 128, 512) e icon.ico.

Necesita `rsvg-convert`. El ICO lleva entradas PNG (16, 32, 48, 256) con la cabecera escrita a mano.
Uso: python3 scripts/desktop_icons.py
"""
import struct
import subprocess
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
SVG = RAIZ / "public" / "brand" / "gvmk.svg"
SALIDA = RAIZ / "desktop" / "app" / "iconos"
PNG = {"32x32.png": 32, "64x64.png": 64, "128x128.png": 128, "icon.png": 512}
TAMANOS_ICO = (16, 32, 48, 256)


def render(tam: int) -> bytes:
    return subprocess.run(
        ["rsvg-convert", "-w", str(tam), "-h", str(tam), "-f", "png", str(SVG)],
        check=True, capture_output=True,
    ).stdout


def empaquetar_ico(entradas: list[tuple[int, bytes]]) -> bytes:
    """ICONDIR (6 bytes) + un ICONDIRENTRY (16) por imagen + los PNG; 256 se escribe como 0."""
    cabecera = struct.pack("<HHH", 0, 1, len(entradas))
    desplazamiento = 6 + 16 * len(entradas)
    directorio, datos = b"", b""
    for tam, png in entradas:
        lado = 0 if tam >= 256 else tam
        directorio += struct.pack("<BBBBHHII", lado, lado, 0, 0, 1, 32, len(png), desplazamiento + len(datos))
        datos += png
    return cabecera + directorio + datos


def main() -> int:
    SALIDA.mkdir(parents=True, exist_ok=True)
    for nombre, tam in PNG.items():
        (SALIDA / nombre).write_bytes(render(tam))
    (SALIDA / "icon.ico").write_bytes(empaquetar_ico([(t, render(t)) for t in TAMANOS_ICO]))
    print(f"iconos escritos en {SALIDA.relative_to(RAIZ)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
