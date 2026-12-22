# Publishing a product in the marketplace

The marketplace is a web page where people download Galivelop products. It builds a catalog from a list of
repositories: each product describes itself in a manifest, and the downloads stay in that repository's GitHub releases.
It lists public repositories that have a stable release and a valid manifest. The marketplace is in beta: until 1.0.0
the manifest format may change.

## Checklist

1. Add `galivelop-product.json` at the root of your repository and commit it.
2. Tag and publish a stable release with its downloads and `SHA256SUMS`.
3. Get your repository added to the product list, [`products.json`](../products.json), as `owner/name`, with a pull
   request to this repository.

The manifest is read **at the tag of your latest stable release**, not on your default branch. Commit it before you
tag; a later change to it takes effect with your next release. The icon is read at the same tag.

## Example manifest

```json
{
  "schemaVersion": 1,
  "id": "my-tool",
  "name": "My Tool",
  "description": {
    "es": "Renombra archivos por lotes.",
    "gl": "Renomea ficheiros por lotes.",
    "en": "Renames files in batches."
  },
  "icon": "assets/icon.png",
  "license": "MIT",
  "website": "https://github.com/example/my-tool",
  "platforms": {
    "linux-x64": [
      { "type": "appimage", "asset": "my-tool_*_x86_64.AppImage" },
      { "type": "deb", "asset": "my-tool_*_amd64.deb" }
    ],
    "windows-x64": [{ "type": "nsis", "asset": "my-tool_*_x64-setup.exe" }]
  }
}
```

More examples are in [`schema/examples/`](../schema/examples/), and the full rules in
[the schema](../schema/galivelop-product.schema.json).

## Fields

All of these are required, and no other field is allowed (not even `$schema`).

| Field | Rules |
|---|---|
| `schemaVersion` | The number `1`. |
| `id` | Lowercase letters and digits, in groups separated by single hyphens. Not `gl`, `en`, `assets` or `brand`. It must be unique: if two repositories use it, only the first in the product list appears. |
| `name` | Name shown to people; not blank. |
| `description` | An object with `es`, `gl` and `en`, none blank. |
| `icon` | Path from the repository root to an image: no leading `/`, no `..`, no backslash, not a URL. A square image works best. Nothing checks that the file exists, so a wrong path shows a broken image. |
| `license` | SPDX identifier or expression; not blank. |
| `website` | An `https://` URL; your repository URL is fine. |
| `platforms` | `linux-x64` (SteamOS included), `windows-x64` or both, each with a list of at least one download. |

Each download has a `type` and, depending on it, `asset` and `instructions`:

| `type` | Platforms | `asset` | `instructions` |
|---|---|---|---|
| `appimage` | `linux-x64` | required | optional |
| `deb` | `linux-x64` | required | optional |
| `nsis` | `windows-x64` | required | optional |
| `script` | both | optional | required without `asset` |
| `plugin` | both | optional | required without `asset` |

For `nsis`, `gvmarket` installs by running the installer with `/S` (silent), and removes by running the uninstaller
named by the `UninstallString` of the Windows registry key `Software\Microsoft\Windows\CurrentVersion\Uninstall\<id>`,
where `<id>` is the product `id` of your manifest. Make your installer write that key (NSIS: `WriteRegStr HKCU` or
`HKLM` with that name), or `gvmarket remove` will take the product as already uninstalled: it only offers
to forget its entry, and the program stays until the person removes it from Windows settings.

A type appears at most once per platform. `instructions` is an object with `es`, `gl` and `en`, like `description`.

Order matters: the main button of the product page offers the first download that has a file for the visitor's
platform. The page also shows each file's size, its SHA-256 when published, and your instructions.

## Asset patterns

`asset` is the name of a file attached to the release. `*` is the only wildcard; it lets the pattern survive version
changes. The pattern must cover the whole name, is case-sensitive and must match **exactly one** file of the release.
It cannot be only `*`, and cannot contain `/`, spaces, control characters or `? [ ] { }`.

## Releases

A release is stable when all of these hold:

- it is neither a draft nor marked as a pre-release;
- its tag has no `alpha`, `beta` or `rc` word, and does not end in an `a` or `b` suffix after a number
  (`v1.0.0b` and `v2.0.0a1` are pre-releases).

Among stable releases, the highest version number in the tag wins (`v1.2.3` or `1.2.3`), not the newest date. Tags
that are not version numbers rank below those that are, and among themselves by publication date. The page shows the
tag without its leading `v`.

Create the release as a draft, attach every file and then publish it, so the catalog is never built from half of it.

## SHA256SUMS

Attach a file named exactly `SHA256SUMS` to the release. It is **recommended now and will be required from 0.9.0**: a
product without it will then be left out of the catalog.

Each line is the 64-hex-digit hash, one or more spaces or tabs, an optional `*`, and the file name exactly as it
appears in the release, with no directory (`./name` does not match). Other lines are ignored without a warning, so
check that the hashes show up.

On Linux, in a folder with the release files (adjust `my-tool_*` to your names):

```sh
sha256sum -- my-tool_* > SHA256SUMS
```

On Windows PowerShell:

```powershell
Get-ChildItem -File my-tool_* |
  ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name } |
  Set-Content -Encoding ascii SHA256SUMS
```

Keep `-Encoding ascii` (and file names in ASCII): a UTF-16 file, which Windows PowerShell writes with `>`, is not read.

## Check your manifest

Clone this repository (Node 22.18 or newer) and run `npm ci`. Then, from its root, with the path to your manifest as
the last argument:

```sh
node -e "import('./src/generator/validate.ts').then(({ validateManifest }) => { const result = validateManifest(JSON.parse(require('fs').readFileSync(process.argv[1], 'utf8'))); console.log(result.ok ? 'valid' : result.errors.join('\n')); process.exitCode = result.ok ? 0 : 1; })" ../my-tool/galivelop-product.json
```

This checks the manifest only. After publishing the release, you can also check the patterns and `SHA256SUMS` against
GitHub: write a `my-list.json` containing `{ "repos": ["owner/name"] }` and run

```sh
npm run catalog -- --products my-list.json --out my-catalog.json
```

Read the `::warning::` and `::notice::` lines (the command succeeds even with them) and look for `sha256` in
`my-catalog.json`. A `GITHUB_TOKEN` environment variable is optional.

## When the change shows up

A GitHub Action rebuilds the catalog and the page every day, and maintainers can also run it by hand.

If the manifest is missing or invalid, a pattern does not match exactly one file, `SHA256SUMS` cannot be downloaded or
GitHub cannot be read, the **last good entry is kept** and the run shows a warning. A product that was never listed
stays out. A repository that becomes private, is deleted or has no stable release left is removed.
