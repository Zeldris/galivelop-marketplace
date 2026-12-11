// Node only (used by the catalog generator): the page must not import this file.
import { Ajv2020, type ErrorObject, type ValidateFunction } from 'ajv/dist/2020.js';
import manifestSchema from '../../schema/galivelop-product.schema.json' with { type: 'json' };
import productsSchema from '../../schema/products.schema.json' with { type: 'json' };
import type { Manifest, ProductList } from '../data/types.ts';

export type Validation<T> = { ok: true; value: T } | { ok: false; errors: string[] };

// `verbose` gives each error the schema that rejected it, whose description explains the rule.
const ajv = new Ajv2020({ allErrors: true, verbose: true, strict: true, strictRequired: false });

function describe({ instancePath, keyword, message, params, parentSchema }: ErrorObject): string {
  const where = instancePath || '/';
  const extra = keyword === 'additionalProperties' ? ` '${params.additionalProperty}'` : '';
  const allowed = keyword === 'enum' ? ` (${params.allowedValues.join(', ')})` : '';
  const rule = keyword === 'pattern' || keyword === 'enum' ? parentSchema?.description : undefined;
  return `${where}: ${message}${extra}${allowed}${rule ? `. ${rule}` : ''}`;
}

function run<T>(check: ValidateFunction, value: unknown): Validation<T> {
  if (check(value)) return { ok: true, value: value as T };
  // `if` errors only repeat that the `then` branch failed.
  const errors = (check.errors ?? []).filter((error) => error.keyword !== 'if').map(describe);
  return { ok: false, errors };
}

const manifest = ajv.compile(manifestSchema);
const productList = ajv.compile(productsSchema);

export function validateManifest(value: unknown): Validation<Manifest> {
  return run<Manifest>(manifest, value);
}

export function validateProductList(value: unknown): Validation<ProductList> {
  return run<ProductList>(productList, value);
}
