// node src/generator/cli.ts [--products products.json] [--previous <file or https URL>] [--out public/catalog.json] [--smoke]
import { run } from './run.ts';

process.exitCode = await run(process.argv.slice(2), {
  fetch,
  env: process.env,
  log: (line) => console.log(line),
  now: new Date(),
});
