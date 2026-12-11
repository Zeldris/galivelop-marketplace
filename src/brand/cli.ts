// node src/brand/cli.ts sync [--portal <checkout>] [--ref <ref>]
// node src/brand/cli.ts check
import { check } from './check.ts';
import { ROOT } from './files.ts';
import { sync } from './sync.ts';

const [command, ...argv] = process.argv.slice(2);
const log = (line: string) => console.log(line);

try {
  if (command === 'sync') await sync(argv, ROOT, log);
  else if (command === 'check') await check(ROOT, fetch, log);
  else throw new Error(`unknown command "${command ?? ''}": use sync or check`);
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
