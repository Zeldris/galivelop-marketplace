// node src/seo/cli.ts [build folder]   (SITE_URL: address of the published site)
import { run } from './run.ts';

console.log(await run(process.argv[2] ?? 'dist', process.env));
