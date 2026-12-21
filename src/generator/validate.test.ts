import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import manifestSchema from '../../schema/galivelop-product.schema.json';
import productsSchema from '../../schema/products.schema.json';
import { INSTALL_TYPES, LANGUAGES, PACKAGE_TYPES, PLATFORM_TYPES, PLATFORMS, type Download, type Manifest } from '../data/types.ts';
import { validateManifest, validateProductList } from './validate.ts';

const root = new URL('../../', import.meta.url);
const readJson = (path: string): unknown => JSON.parse(readFileSync(new URL(path, root), 'utf8'));
const examples = readdirSync(new URL('schema/examples/', root));
const example = (name: string) => readJson(`schema/examples/${name}.json`) as Manifest;

const text = { es: 'a', gl: 'b', en: 'c' };
const valid = {
  schemaVersion: 1,
  id: 'some-product',
  name: 'Some product',
  description: text,
  icon: 'assets/icon.png',
  license: 'MIT',
  website: 'https://example.com/product',
  platforms: { 'linux-x64': [{ type: 'appimage', asset: 'product-*.AppImage' }] },
};

function errorsOf(value: unknown): string {
  const result = validateManifest(value);
  return result.ok ? '' : result.errors.join('\n');
}
const withField = (field: string, value: unknown) => errorsOf({ ...valid, [field]: value });
const withDownload = (platform: string, download: unknown) => withField('platforms', { [platform]: [download] });

describe('manifest validation', () => {
  it.each(examples)('accepts the example %s', (file) => {
    expect(validateManifest(readJson(`schema/examples/${file}`))).toMatchObject({ ok: true });
  });

  it('accepts the base manifest used by the rejection cases', () => {
    expect(validateManifest(valid)).toEqual({ ok: true, value: valid });
  });

  it('rejects something that is not an object', () => {
    expect(errorsOf([])).toContain('/: must be object');
  });

  it.each(manifestSchema.required)('requires %s', (field) => {
    const rest: Record<string, unknown> = { ...valid };
    delete rest[field];
    expect(errorsOf(rest)).toContain(`must have required property '${field}'`);
  });

  it('rejects unknown properties at every level, naming them', () => {
    const extra = "must NOT have additional properties 'extra'";
    expect(withField('extra', 1)).toContain(`/: ${extra}`);
    expect(withField('description', { ...text, extra: 'x' })).toContain(`/description: ${extra}`);
    expect(withField('platforms', { ...valid.platforms, extra: [] })).toContain(`/platforms: ${extra}`);
    expect(withDownload('linux-x64', { type: 'deb', asset: 'a.deb', extra: 1 })).toContain(`/platforms/linux-x64/0: ${extra}`);
  });

  it('does not ask for instructions on a download of an unknown type', () => {
    const errors = withDownload('linux-x64', { type: 'bogus' });
    expect(errors).toContain('/platforms/linux-x64/0/type: must be equal to one of the allowed values');
    expect(errors).not.toContain('instructions');
  });

  it('reports each error once', () => {
    expect(withField('platforms', { 'linux-x64': {} })).toBe('/platforms/linux-x64: must be array');
  });

  it('rejects another schema version', () => {
    expect(withField('schemaVersion', 2)).toContain('/schemaVersion: must be equal to constant');
  });

  it.each(['Product', 'a--b', '-a', 'a-', 'a_b', ''])('rejects the id %j', (id) => {
    expect(withField('id', id)).toMatch(/\/id: must match pattern .*Product identifier/);
  });

  it.each(['gl', 'en', 'assets', 'brand'])('rejects the reserved id %j', (id) => {
    expect(withField('id', id)).toMatch(/\/id: must NOT be valid/);
  });

  it.each(['name', 'license'])('rejects an empty %s', (field) => {
    expect(withField(field, ' ')).toMatch(new RegExp(`/${field}: must match pattern .*not blank`));
  });

  it.each(LANGUAGES)('requires the %s description, not empty', (language) => {
    const missing: Record<string, string> = { ...text };
    delete missing[language];
    expect(withField('description', missing)).toContain(`/description: must have required property '${language}'`);
    expect(withField('description', { ...text, [language]: '' })).toContain(`/description/${language}: must match pattern`);
  });

  it.each(['/icon.png', '../icon.png', 'a/../icon.png', 'a/..', 'https://x/icon.png', 'data:image/png', 'a\\..\\icon.png', ''])(
    'rejects the icon path %j',
    (icon) => {
      expect(withField('icon', icon)).toMatch(/\/icon: must match pattern .*relative to the repository root/);
    },
  );

  it.each(['a\n/../x.png', 'a\r/../x.png', 'a\u2028/../x.png', 'icon.png\n', 'a\u0000.png', 'a\t.png'])(
    'rejects control characters in the icon path %j',
    (icon) => {
      expect(withField('icon', icon)).toMatch(/\/icon: must match pattern .*no control characters or line breaks/);
    },
  );

  it('accepts dots in an icon path that are not a `..` segment', () => {
    expect(withField('icon', '.github/icon..v2.png')).toBe('');
  });

  it.each(['http://example.com', 'example.com', 'https://', 'https://exa mple.com'])('rejects the website %j', (website) => {
    expect(withField('website', website)).toMatch(/\/website: must match pattern .*https URL/);
  });

  it('needs at least one platform, each with at least one download', () => {
    expect(withField('platforms', {})).toContain('/platforms: must NOT have fewer than 1 properties');
    expect(withField('platforms', { 'windows-x64': [] })).toContain('/platforms/windows-x64: must NOT have fewer than 1 items');
  });

  it('requires a known install type', () => {
    expect(withDownload('linux-x64', { asset: 'a' })).toContain("must have required property 'type'");
    expect(withDownload('linux-x64', { type: 'msi', asset: 'a' })).toMatch(/0\/type: must be equal to one of the allowed values/);
  });

  it.each(PACKAGE_TYPES)('requires an asset for %s, even with instructions', (type) => {
    const platform = type === 'nsis' ? 'windows-x64' : 'linux-x64';
    expect(withDownload(platform, { type, instructions: text })).toBe(
      `/platforms/${platform}/0: must have required property 'asset'`,
    );
  });

  it.each(['script', 'plugin'])('accepts %s with only an asset or only instructions, not with neither', (type) => {
    expect(withDownload('linux-x64', { type, asset: 'a.sh' })).toBe('');
    expect(withDownload('windows-x64', { type, instructions: text })).toBe('');
    expect(withDownload('linux-x64', { type })).toBe("/platforms/linux-x64/0: must have required property 'instructions'");
  });

  it('needs the three languages in instructions', () => {
    expect(withDownload('linux-x64', { type: 'script', instructions: { es: 'a', en: 'c' } })).toContain(
      "0/instructions: must have required property 'gl'",
    );
  });

  it.each([
    ['linux-x64', 'nsis'],
    ['windows-x64', 'appimage'],
    ['windows-x64', 'deb'],
  ])('rejects under %s the type %s', (platform, type) => {
    expect(withDownload(platform, { type, asset: 'a' })).toMatch(
      new RegExp(`/platforms/${platform}/0/type: must be equal to one of the allowed values`),
    );
  });

  it.each([...INSTALL_TYPES])('rejects the type %s twice in one platform', (type) => {
    const platform = type === 'nsis' ? 'windows-x64' : 'linux-x64';
    const downloads = [{ type, asset: 'a' }, { type, asset: 'b' }];
    expect(withField('platforms', { [platform]: downloads })).toBe(
      `/platforms/${platform}: Only one ${type} download per platform.`,
    );
  });

  it('accepts the same type on two platforms, next to different types', () => {
    const downloads = [{ type: 'script', asset: 'a' }, { type: 'plugin', asset: 'b' }];
    expect(withField('platforms', { 'linux-x64': downloads, 'windows-x64': downloads })).toBe('');
  });

  it.each([
    ['linux-x64', '(appimage, deb, script, plugin). nsis is only for windows-x64.'],
    ['windows-x64', '(nsis, script, plugin). appimage and deb are only for linux-x64.'],
  ])('reports an unknown type under %s once, with the types allowed there', (platform, allowed) => {
    expect(withDownload(platform, { type: 'msi', asset: 'a' })).toBe(
      `/platforms/${platform}/0/type: must be equal to one of the allowed values ${allowed}`,
    );
  });

  it.each(['dir/a.deb', 'a?.deb', 'a[0-9].deb', '{a,b}.deb', ''])('rejects the asset pattern %j', (asset) => {
    expect(withDownload('linux-x64', { type: 'deb', asset })).toMatch(/0\/asset: must match pattern .*only wildcard/);
  });
});

describe('asset pattern limits', () => {
  it.each(['*', '**', ' a', 'a b.deb', 'a\n', 'a\u0000.deb', 'a\u007f.deb'])('rejects the asset pattern %j', (asset) => {
    expect(withDownload('linux-x64', { type: 'deb', asset })).toMatch(/0\/asset: must match pattern .*whitespace, control characters/);
  });

  it('accepts a wildcard next to a literal part', () => {
    expect(withDownload('linux-x64', { type: 'deb', asset: '*.deb' })).toBe('');
  });
});

describe('product list validation', () => {
  const listErrors = (value: unknown) => {
    const result = validateProductList(value);
    return result.ok ? '' : result.errors.join('\n');
  };

  it('accepts products.json', () => {
    expect(validateProductList(readJson('products.json'))).toMatchObject({ ok: true });
  });

  it('rejects a missing list and unknown properties', () => {
    expect(listErrors({})).toContain("must have required property 'repos'");
    expect(listErrors({ repos: [], extra: 1 })).toContain("must NOT have additional properties 'extra'");
  });

  it.each(['repo', 'owner/', '/name', 'owner/a/b', 'https://github.com/owner/name', 'owner/..'])('rejects the repo %j', (repo) => {
    expect(listErrors({ repos: [repo] })).toMatch(/\/repos\/0: must match pattern .*owner\/name/);
  });

  it('rejects repos that differ only in letter case, keeping mixed case valid', () => {
    expect(listErrors({ repos: ['Zeldris/Galivelop-workflow', 'zeldris/other'] })).toBe('');
    expect(listErrors({ repos: ['Zeldris/Galivelop-workflow', 'a/b', 'zeldris/galivelop-WORKFLOW'] })).toBe(
      "/repos/2: 'zeldris/galivelop-WORKFLOW' repeats /repos/0 (letter case does not count)",
    );
  });

  it('reports repeats by letter case together with other errors', () => {
    const errors = listErrors({ repos: ['a/b', 'A/B', 'bad'] });
    expect(errors).toContain("/repos/1: 'A/B' repeats /repos/0 (letter case does not count)");
    expect(errors).toContain('/repos/2: must match pattern');
  });

  it('rejects a repeated repo', () => {
    expect(listErrors({ repos: ['a/b', 'a/b'] })).toContain('/repos: must NOT have duplicate items');
  });
});

describe('types and schema', () => {
  const { $defs, properties } = manifestSchema;

  it('share the enums', () => {
    const platformTypes = PLATFORMS.map((platform) => properties.platforms.properties[platform].items.properties.type.enum);
    expect(platformTypes).toEqual(PLATFORMS.map((platform) => [...PLATFORM_TYPES[platform]]));
    expect(new Set(platformTypes.flat())).toEqual(new Set(INSTALL_TYPES));
    expect($defs.download.allOf[0].if?.properties?.type.enum).toEqual([...PACKAGE_TYPES]);
    expect(Object.keys(properties.platforms.properties)).toEqual([...PLATFORMS]);
    expect($defs.localizedText.required).toEqual([...LANGUAGES]);
    expect(Object.keys($defs.localizedText.properties)).toEqual([...LANGUAGES]);
  });

  // Checked by `tsc` (npm run build): an unused `@ts-expect-error` is an error.
  it('reject a package type on the wrong platform', () => {
    const wrong: Manifest['platforms'][] = [
      // @ts-expect-error nsis is only for windows-x64
      { 'linux-x64': [{ type: 'nsis', asset: 'a' }] },
      // @ts-expect-error appimage is only for linux-x64
      { 'windows-x64': [{ type: 'appimage', asset: 'a' }] },
      // @ts-expect-error deb is only for linux-x64
      { 'windows-x64': [{ type: 'deb', asset: 'a' }] },
    ];
    for (const platforms of wrong) expect(withField('platforms', platforms)).toContain('/type: must be equal to one of');
  });

  it('share the field names', () => {
    expect(Object.keys(properties)).toEqual(manifestSchema.required);
    expect(Object.keys(properties)).toEqual(Object.keys(valid));
    expect(Object.keys(productsSchema.properties)).toEqual(['repos']);
  });
});

describe('asset patterns of the examples', () => {
  // Real release asset names (gh release view, 2026-12-11), from the latest release of each product (two for those with an older one).
  const releases: Record<string, string[][]> = {
    'galivelop-terminal': [
      ['galivelop-terminal-linux.AppImage', 'galivelop-terminal-linux.deb', 'galivelop-terminal-windows.exe', 'SHA256SUMS'],
    ],
    'galivelop-shared-dealer': [
      ['gvsd-app_0.1.0_amd64.deb', 'gvsd-app_0.1.0_x64-setup.exe', 'gvsd-app_0.1.0_x86_64.AppImage'],
      ['gvsd-app_0.1.0-alpha.2_amd64.deb', 'gvsd-app_0.1.0-alpha.2_x64-setup.exe', 'gvsd-app_0.1.0-alpha.2_x86_64.AppImage'],
    ],
  };
  const matches = (pattern: string, name: string) =>
    new RegExp(`^${pattern.split('*').map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('.*')}$`).test(name);
  const downloads = (name: string): Download[] => Object.values(example(name).platforms).flat();

  it.each(Object.keys(releases))('%s: each pattern matches exactly one asset of each release', (product) => {
    const patterns = downloads(product).map((download) => download.asset ?? '');
    expect(patterns).toHaveLength(3);
    for (const names of releases[product]) {
      for (const pattern of patterns) {
        expect(names.filter((name) => matches(pattern, name)), pattern).toHaveLength(1);
      }
    }
  });

  it('cover every example with an asset', () => {
    const withAssets = examples
      .map((file) => file.replace('.json', ''))
      .filter((name) => downloads(name).some((download) => download.asset));
    expect(withAssets.sort()).toEqual(Object.keys(releases).sort());
  });
});
