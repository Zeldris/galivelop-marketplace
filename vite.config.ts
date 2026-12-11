/// <reference types="vitest/config" />
import react from '@vitejs/plugin-react';
import { configDefaults, defineConfig } from 'vitest/config';

// GitHub Pages serves the site at https://zeldris.github.io/galivelop-marketplace/.
// With a custom domain, build with BASE_PATH=/ .
export default defineConfig({
  base: process.env.BASE_PATH ?? '/galivelop-marketplace/',
  plugins: [react()],
  // Subagent worktrees (.claude/worktrees/) carry their own copy of the tests: they do not run from here.
  test: { exclude: [...configDefaults.exclude, '.claude/**'] },
});
