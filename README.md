# galivelop-marketplace

One place to download every Galivelop product: it gathers the installers of the Galivelop projects that ship one.

Status: 0.2.0, beta. It has the catalog and the page that lists it. Each download comes from the product's own GitHub
releases, so a product appears once it publishes a manifest and a release. Until 1.0.0 the manifest format may change.
To publish a product, follow the [authors' guide](docs/authors-guide.md).

## Build and test

Needs Node 22.18 or newer. `npm ci`, then `npm run dev` for a local server, or `npm run check` for tests, types and the
build (output in `dist/`). The brand files are copies from the Portal: `npm run brand:sync` refreshes them and
`npm run brand:check` warns when they drift (see [docs/marca.md](docs/marca.md), in Spanish).

## Licence

MIT, see [LICENSE](LICENSE). Each product distributed here keeps its own licence. The bundled third-party agent
skills keep theirs (`.claude/skills/LICENSE-mattpocock-skills`).
