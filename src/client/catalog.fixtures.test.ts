// The shared cases of fixtures/client/catalog.json: desktop/nucleo/src/catalogo.rs runs the same ones, so the two
// implementations of the catalog rules cannot drift.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { CatalogProduct } from '../data/types.ts';
import { chooseDownload, CONTROL, DEFAULT_CATALOG_URL, isValidId, MAX_CATALOG_BYTES, parseCatalog, RESERVED_IDS, validateProduct } from './catalog.ts';

interface Case {
  name: string;
  input: any;
  expected: { ok: unknown } | { error: string };
}

const cases: Record<string, Case[]> = JSON.parse(readFileSync('fixtures/client/catalog.json', 'utf8'));

const ids = (value: unknown) => parseCatalog(value).products.map((product) => product.id);

const constants: Record<string, unknown> = { DEFAULT_CATALOG_URL, MAX_CATALOG_BYTES, RESERVED_IDS };

const run: Record<string, (input: any) => unknown> = {
  constants: (name: string) => constants[name],
  isValidId,
  control: (value: string) => CONTROL.test(value),
  validateProduct: ({ value, where }) => {
    validateProduct(value, where);
    return (value as CatalogProduct).id;
  },
  parseCatalog: ids,
  // What loadCatalog does with the text it reads.
  parseCatalogText: (text: string) => {
    let value: unknown;
    try {
      value = JSON.parse(text);
    } catch {
      throw new Error('not valid JSON');
    }
    return ids(value);
  },
  chooseDownload: ({ product, options }) => {
    validateProduct(product);
    return chooseDownload(product, options);
  },
};

it('has a runner for every function of the fixture and the other way round', () => {
  expect(Object.keys(cases).sort()).toEqual(Object.keys(run).sort());
});

describe.each(Object.keys(run))('shared cases of %s', (name) => {
  const list = cases[name] ?? [];

  it('has cases', () => {
    expect(list.length).toBeGreaterThan(0);
  });

  it.each(list)('$name', ({ input, expected }) => {
    let result: Case['expected'];
    try {
      result = { ok: run[name](input) };
    } catch (error) {
      result = { error: (error as Error).message };
    }
    expect(result).toEqual(expected);
  });
});
