# galivelop-marketplace

One place to download every Galivelop product: it gathers the installers of the Galivelop projects that ship one.

Status: 0.2.0, beta. It has the catalog and the page that lists it. Each download comes from the product's own GitHub
releases, so a product appears once it publishes a manifest and a release. Until 1.0.0 the manifest format may change.
To publish a product, follow the [authors' guide](docs/authors-guide.md).

## Build and test

Needs Node 22.18 or newer. `npm ci`, then `npm run dev` for a local server, or `npm run check` for tests, types and the
build (output in `dist/`). The brand files are copies from the Portal: `npm run brand:sync` refreshes them and
`npm run brand:check` warns when they drift (see [docs/marca.md](docs/marca.md), in Spanish).

## Command-line client

`gvmarket` lists, installs, updates and removes the products of the catalog from a terminal (Linux x86_64; Windows x86_64 in progress, see the roadmap).
`npm run client:build` writes it to `dist-client/gvmarket` (`gvmarket.exe` on Windows), a single executable that needs no Node. Each one is built on its own system.

```
gvmarket list
gvmarket install <id>
gvmarket update [<id>]
gvmarket remove <id>
```

`--catalog <file or https URL>` replaces the published catalog. Every download is https only and its sha256 is checked
against the catalog; it asks for confirmation in a terminal and never without one. AppImages go to
`~/Desktop/galivelop-apps` with a menu entry (those an earlier version left in `~/Applications` are moved there by
`gvmarket update`); what it installed is recorded in `~/.local/share/gvmarket` (`%LOCALAPPDATA%\gvmarket` on Windows, where it runs NSIS installers silently). Messages follow `LANG` (es, gl, en). The
contract is in [docs/design/marketplace.md](docs/design/marketplace.md), in Spanish.

## Licence

MIT, see [LICENSE](LICENSE). Each product distributed here keeps its own licence. The bundled third-party agent
skills keep theirs (`.claude/skills/LICENSE-mattpocock-skills`).
