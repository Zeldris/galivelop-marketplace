# Inventario de instaladores (2026-12-10)

Cómo se instala hoy cada proyecto público de Galivelop. Es la base para decidir formato y distribución del
marketplace. Solo incluye repos públicos; las rutas son relativas a cada repo y la visibilidad y las releases son las
que devolvía `gh repo view` ese día.

| Proyecto | Visibilidad | Qué es | Plataformas | Cómo se instala / actualiza (rutas) | Publica releases |
|---|---|---|---|---|---|
| galivelop-image-generator | public | Generador de imágenes local `gimg` | Linux (Vulkan), con Python 3.10+ | `instalar.sh` (launcher `gimg` en `~/.local/bin`, motor sd.cpp fijado con sha256, modelos de `gimg/models.json`); `arrancar.sh` abre la UI; `python3 -m gimg` desde el repo | Sí: `.github/workflows/release.yml` en `v*.*.*`, release v0.9.1 sin assets (solo notas); `releases.py` |
| galivelop-voice-generator | public | Generador de voz `gvoice` (motor qwentts.cpp) | Linux (native, SteamOS, flatpak) | `instalar.sh` (compila el motor, descarga modelos, `--verif` para el filtro de tomas); `GVOICE_ENGINE=qwentts` | Parcial: `releases.py` (suggest/bump/notes), sin workflow de release en `.github/workflows/`; release v0.2.0 sin assets |
| galivelop-terminal | public | GVTerm: mod de Claude Code + temas de terminal + Instalador de escritorio | Linux (AppImage, deb), Windows (NSIS .exe) | `installer/` (app Rust+Freya, empaquetado con cargo-packager en `installer/app/Cargo.toml`); mod como plugin: `.claude-plugin/marketplace.json` + `claude plugin marketplace add Zeldris/galivelop-terminal` | Sí: `.github/workflows/paquetes.yml` (AppImage, deb, NSIS, SHA256SUMS; en tag `vX.Y.Z` crea la release); release v1.0.12 con 4 assets |
| galivelop-shared-dealer | public | GVSDealer `gvsd` (CLI Python + app de escritorio) | Linux (AppImage, deb; binario para Steam Deck), Windows (NSIS por usuario) | `pyproject.toml` `[project.scripts] gvsd = "gvsd.cli:main"`; README: `pip install --user` como setup script en la nube; `app/` empaquetado | Sí: `.github/workflows/release.yml` (tag `v*`, prerelease si a/b/rc) y `app-binary.yml` (binario para la Deck); release v0.1.0 con 3 assets |
| Instalador-WMF-Tarkor | public | Instalador de la app de escritorio Tarkor (World-Maker-Fantasy) | Windows (NSIS), Linux (AppImage, deb) | Tauri: `app/src-tauri/tauri.conf.json` (`targets: nsis, appimage, deb`), plantilla `app/src-tauri/windows/installer.nsi`, desinstalador `tools/qa/desinstalar-windows.ps1`; CI `.github/workflows/app.yml` construye e instala/desinstala | No todavía: solo CI (`app.yml`, `check.yml`), sin workflow de release; sin releases |
| Galivelop-workflow | public | Flujo de trabajo Galivelop v0.10.2 (scripts, skills, plugin) | Cualquiera con Claude Code | No es paquete: se copia en cada proyecto con `gw-init` / `gw-update` (`scripts/`, `.claude-plugin/marketplace.json`, `.claude-plugin/plugin.json`) | Sí: `.github/workflows/release.yml` en tag `v*.*.*`; release v0.10.2 sin assets |
| galivelop-ade | public | ADE, editor en Rust (workspace `crates/gvade`) | Windows y Linux en CI (`windows.yml`) | No hay instalador todavía; CI de Windows sube binarios como artefactos de workflow | No (sin release) |
| galivelop-artifacts | public | Librería `gart` (vendor, paquetes) | — | Sin instalador; `python3 -m gart vendor`; release check en tag | Sí: `.github/workflows/release.yml` (tabla de vendor como artefacto); release v0.1.0 con 1 asset |
| galivelop-forge | public | Pipeline de datasets y entrenamiento `gforge` | Python 3.8+ | `pyproject.toml` (setuptools, sin entry points, extra `unsloth`) | No (`docs/records/release-0.1.0.md` existe, sin release en GitHub) |
| galivelop-models | public | Catálogo de modelos y CLI `gmod` | Python | `pyproject.toml` `gmod = "gmod.cli:main"` | No workflow de release; release v0.1.0 sin assets |
| galivelop-runtime | public | Núcleo de ejecución `grun` (cola, worker, candado) | Python | Paquete `grun/` sin entry points ni instalador | No workflow; release v0.1.0 sin assets |
| galivelop-watch | public | Vigilancia `gvwatch` | Python | `pyproject.toml` sin entry points; sin instalador | No |
| galivelop-worlds | public | Mundos `gworld` | Python | `pyproject.toml` sin entry points; sin instalador | No workflow; release v0.4.0 sin assets |
| Portal-Galivelop | public | Portal web (Vite + front) | Web | Despliegue a GitHub Pages con `.github/workflows/pages.yml` (push a main); no es instalador | No (Pages, sin release) |
| World-Maker-Fantasy | public | Juego Tarkor (backend, frontend, image/voice/map generator) | Windows, Linux | Sin instalador propio: lanzadores `iniciar-tarkor.bat`, `iniciar-tarkor.sh`, `detener-tarkor.sh`, `actualizar-mundo.sh`; el instalador es Instalador-WMF-Tarkor | No (sin release) |

## Patrones

- **Scripts de instalación sin root:** `instalar.sh` (image-generator y voice-generator): instalan en la máquina del
  usuario y descargan motor y modelos.
- **Paquetes de escritorio:** AppImage y deb en Linux, NSIS por usuario en Windows (terminal, shared-dealer, Tarkor),
  con Tauri o cargo-packager. Sin firma de código.
- **Plugin de Claude Code:** terminal y Galivelop-workflow.
- **Python:** `pip` o `python3 -m` desde el repo; entre estos, solo `gvsd` y `gmod` declaran `[project.scripts]`.
- **Releases:** workflow en tag en image-generator, terminal, shared-dealer, artifacts y Galivelop-workflow; con assets,
  solo terminal, shared-dealer y artifacts. Tarkor aún no publica ninguna.
