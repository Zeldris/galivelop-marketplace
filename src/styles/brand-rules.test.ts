// The Portal's src/estilos/marca.test.ts, adapted: the mechanical brand rules (see docs/marca.md) over every style
// sheet of src/. A line may skip them with `/* marca: permitido, <reason> */` on the line before (the literal comment
// the Portal's copied sheet uses).
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const SRC = fileURLToPath(new URL('../', import.meta.url));

function sheetPaths(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? sheetPaths(join(dir, e.name)) : e.name.endsWith('.css') ? [join(dir, e.name)] : [],
  );
}

/** The CSS with its comments blanked (same line count): the code is checked, not what a comment says. */
function withoutComments(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, ' '));
}

const ALLOWED = /^\s*\/\*\s*marca: permitido,\s*\S/;

interface Sheet {
  name: string;
  lines: string[];
  code: string[];
}
const SHEETS: Sheet[] = sheetPaths(SRC).map((path) => {
  const text = readFileSync(path, 'utf8');
  return {
    name: relative(SRC, path),
    lines: text.split('\n'),
    code: withoutComments(text).split('\n'),
  };
});

/** Value of the declaration that starts on line `i` (it may go on in the next ones up to `;` or `}`). */
function valueOf(code: string[], i: number, property: string): string {
  let text = code[i].slice(code[i].indexOf(':', code[i].indexOf(property)) + 1);
  for (let j = i + 1; !/[;}]/.test(text) && j < code.length; j++) text += ' ' + code[j];
  return text.split(/[;}]/)[0].trim();
}

describe('valueOf', () => {
  it('stops at the closing brace when the last declaration has no `;`', () => {
    expect(valueOf(['a { border-radius: 0 }'], 0, 'border-radius')).toBe('0');
    expect(valueOf(['a {', '  border-radius: 0', '}'], 1, 'border-radius')).toBe('0');
  });
});

/** Blur (3rd length) of each shadow of a `box-shadow`. */
function blurs(value: string): number[] {
  if (/^none$/i.test(value)) return [];
  // Colours and `var()` carry commas and numbers that are not lengths.
  const withoutFunctions = value.replace(/\b(?:rgba?|hsla?|color-mix|var)\((?:[^()]|\([^()]*\))*\)/g, ' ');
  return withoutFunctions.split(',').flatMap((shadow) => {
    const lengths = shadow.match(/(?<![\w#.-])-?\d*\.?\d+(?:px|rem|em)?(?![\w%])/g) ?? [];
    return lengths.length >= 3 ? [parseFloat(lengths[2])] : [];
  });
}

function violations(find: (line: string, i: number, sheet: Sheet) => string | null): string[] {
  const out: string[] = [];
  for (const sheet of SHEETS) {
    sheet.code.forEach((line, i) => {
      const reason = find(line, i, sheet);
      const allowed = i > 0 && ALLOWED.test(sheet.lines[i - 1]);
      if (reason && !allowed) out.push(`${sheet.name}:${i + 1}: ${reason} → ${sheet.lines[i].trim()}`);
    });
  }
  return out;
}

/** Selector of the innermost block of each line (`''` outside rules). */
function selectors(code: string[]): string[] {
  const stack: string[] = [];
  let pending = '';
  return code.map((line) => {
    const current = stack.at(-1) ?? '';
    for (const part of line.split(/([{}])/)) {
      if (part === '{') {
        stack.push(pending.trim());
        pending = '';
      } else if (part === '}') {
        stack.pop();
        pending = '';
      } else if (part.includes(';')) pending = part.slice(part.lastIndexOf(';') + 1);
      else pending += ' ' + part;
    }
    return current || (stack.at(-1) ?? '');
  });
}

/** A token block: `:root` (or a list of them), with or without theme (`[data-tema=…]`, `:not(…)`). */
const ROOT_SELECTOR = /^:root(?:\[[^\]]*\]|:not\([^)]*\))*$/;

/** Hand-written colours allowed outside the tokens: white, black and the night (veils and inks over images). */
const LOOSE_COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|okl(?:ab|ch)|lab|lch|hwb|color)\(/gi;
const VALID_COLOUR = /^(?:#fff|#ffffff|#000|#000000)(?![0-9a-f])|^rgba?\(\s*(?:255 255 255|0 0 0|3 9 15)\b/i;

describe('brand style sheets', () => {
  it('covers every sheet of src/', () => {
    expect(SHEETS.map((s) => s.name)).toContain(join('styles', 'portal', 'base.css'));
  });

  it('colours come from the tokens', () => {
    const isRoot = new Map(
      SHEETS.map((s) => [
        s,
        selectors(s.code).map((sel) => sel.split(',').every((x) => ROOT_SELECTOR.test(x.trim()))),
      ]),
    );
    const failures = violations((line, i, sheet) => {
      // A token (`--x: #hex` in `:root`) defines the palette; the rest of the sheet uses it with var().
      if (isRoot.get(sheet)![i] && /^\s*--[\w-]+\s*:/.test(line)) return null;
      const loose = [...line.matchAll(LOOSE_COLOUR)].filter((m) => !VALID_COLOUR.test(line.slice(m.index)));
      return loose.length ? 'colour outside the palette' : null;
    });
    expect(failures).toEqual([]);
  });

  it.each([
    ['backdrop-filter', /backdrop-filter/, 'no background blurs (rule 2)'],
    ['blur(', /blur\(/, 'no blurs (rule 2)'],
    ['-gradient(', /-gradient\(/, 'no background gradients (rule 2)'],
    ['drop-shadow(', /drop-shadow\(/, 'no soft shadows (rules 2 and 4)'],
  ])('does not use %s', (_name, pattern, reason) => {
    expect(violations((line) => (pattern.test(line) ? reason : null))).toEqual([]);
  });

  it('has no soft shadows', () => {
    const failures = violations((line, i, sheet) => {
      // Custom properties shaped like a shadow too (`--sombra`, `--shadow-panel`…).
      const m = line.match(/(?:^|[\s;{])(box-shadow|--[\w-]*(?:sombra|shadow)[\w-]*)\s*:/);
      if (!m) return null;
      const soft = blurs(valueOf(sheet.code, i, m[1])).some((blur) => blur !== 0);
      return soft ? 'shadow with a blur other than 0 (rules 2 and 4)' : null;
    });
    expect(failures).toEqual([]);
  });

  it('does not round corners', () => {
    const failures = violations((line, i, sheet) => {
      // The shorthand and the four single corners (`border-top-left-radius`…).
      const m = line.match(/(border(?:-[a-z]+)*-radius)\s*:/);
      if (!m) return null;
      return /^(?:0(?:px)?)(?:\s+0(?:px)?)*$/.test(valueOf(sheet.code, i, m[1]))
        ? null
        : 'border-radius other than 0 (rule 3)';
    });
    expect(failures).toEqual([]);
  });

  it('the shadow parser tells soft shadows from hairlines', () => {
    expect(blurs('0 12px 32px -18px rgb(19 33 43 / 0.35)')).toEqual([32]);
    expect(blurs('1px 0 0 var(--border), 0 1px 0 var(--border)')).toEqual([0, 0]);
    expect(blurs('0 0 0 2px var(--c)')).toEqual([0]);
    expect(blurs('none')).toEqual([]);
  });

  it('checks the code, not the comments', () => {
    const clean = withoutComments('a /* blur(\nx */ b');
    expect(clean).not.toContain('blur(');
    expect(clean.split('\n')).toHaveLength(2);
    expect(clean.replace(/ +/g, ' ')).toBe('a \n b');
  });
});
