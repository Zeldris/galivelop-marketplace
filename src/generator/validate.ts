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
  const rule = ['pattern', 'enum', 'contains'].includes(keyword) ? parentSchema?.description : undefined;
  return `${where}: ${message}${extra}${allowed}${rule ? `. ${rule}` : ''}`;
}

function run<T>(check: ValidateFunction, value: unknown): Validation<T> {
  if (check(value)) return { ok: true, value: value as T };
  // `if` errors only repeat that the `then` branch failed; those inside `contains` are about the items it skips.
  const errors = (check.errors ?? [])
    .filter((error) => error.keyword !== 'if' && !error.schemaPath.includes('/contains/'))
    .map(describe);
  // A rule shared through `$ref` repeats the error of the schema that includes it.
  return { ok: false, errors: [...new Set(errors)] };
}

const manifest = ajv.compile(manifestSchema);
const productList = ajv.compile(productsSchema);

export function validateManifest(value: unknown): Validation<Manifest> {
  return run<Manifest>(manifest, value);
}

export function validateProductList(value: unknown): Validation<ProductList> {
  const result = run<ProductList>(productList, value);
  if (!result.ok) return result;
  const errors = caseRepeats(result.value.repos);
  return errors.length ? { ok: false, errors } : result;
}

// GitHub ignores letter case in owner/name, and JSON Schema's `uniqueItems` cannot.
function caseRepeats(repos: string[]): string[] {
  const seen = new Map<string, number>();
  return repos.flatMap((repo, index) => {
    const key = repo.toLowerCase();
    const first = seen.get(key);
    if (first === undefined) {
      seen.set(key, index);
      return [];
    }
    return [`/repos/${index}: '${repo}' repeats /repos/${first} (letter case does not count)`];
  });
}
