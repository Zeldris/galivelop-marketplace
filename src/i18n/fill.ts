/**
 * Fills a template of `texts.ts`: `{n}` puts the value of `n` and `{n:singular|plural}` picks the form depending on
 * whether `n` is 1. A missing variable is left as written, so that it shows on the page.
 */
export function fill(template: string, vars?: Record<string, string | number>): string {
  return template.replace(
    /\{(\w+)(?::([^|}]*)\|([^}]*))?\}/g,
    (mark, name: string, one?: string, many?: string) => {
      const value = vars?.[name];
      if (value === undefined) return mark;
      if (one === undefined) return String(value);
      return Number(value) === 1 ? one : (many ?? '');
    },
  );
}
