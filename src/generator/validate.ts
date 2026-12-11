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
  // The count in the message ("at least 0 and no more than 1 valid item(s)") says less than the rule does.
  if (keyword === 'contains' && parentSchema?.description) return `${where}: ${parentSchema.description}`;
  const extra = keyword === 'additionalProperties' ? ` '${params.additionalProperty}'` : '';
  const allowed = keyword === 'enum' ? ` (${params.allowedValues.join(', ')})` : '';
  const rule = ['pattern', 'enum', 'contains'].includes(keyword) ? parentSchema?.description : undefined;
  return `${where}: ${message}${extra}${allowed}${rule ? `. ${rule}` : ''}`;
}

function run<T>(check: ValidateFunction, value: unknown): Validation<T> {
  if (check(value)) return { ok: true, value: value as T };
  // `if` errors only repeat that the `then` branch failed; those inside `contains` are about the items it skips.
  const typeErrors = new Set(
    (check.errors ?? []).filter((e) => e.keyword === 'enum' && e.instancePath.endsWith('/type')).map((e) => e.instancePath.slice(0, -5)),
  );
  const errors = (check.errors ?? [])
    .filter((error) => error.keyword !== 'if' && !error.schemaPath.includes('/contains/'))
    // A download of an unknown type has no rules to follow: the missing `instructions` would only be noise.
    .filter((error) => !(error.keyword === 'required' && typeErrors.has(error.instancePath)))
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
  // Repeats are reported even when something else is wrong, so the list is fixed in one pass.
  const repos = (value as { repos?: unknown } | null)?.repos;
  const repeats = Array.isArray(repos) ? caseRepeats(repos) : [];
  if (result.ok) return repeats.length ? { ok: false, errors: repeats } : result;
  return { ok: false, errors: [...result.errors, ...repeats] };
}

// GitHub ignores letter case in owner/name, and JSON Schema's `uniqueItems` cannot.
function caseRepeats(repos: unknown[]): string[] {
  const seen = new Map<string, number>();
  return repos.flatMap((repo, index) => {
    if (typeof repo !== 'string') return [];
    const key = repo.toLowerCase();
    const first = seen.get(key);
    if (first === undefined) {
      seen.set(key, index);
      return [];
    }
    return [`/repos/${index}: '${repo}' repeats /repos/${first} (letter case does not count)`];
  });
}
