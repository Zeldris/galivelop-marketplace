// Invented catalog entries, only for tests: the app never carries hand-written products (design decision 22).
import type { Catalog, CatalogProduct } from '../data/types';

export const product: CatalogProduct = {
  repo: 'example/demo',
  id: 'demo',
  name: 'Demo',
  description: { es: 'Producto de prueba', gl: 'Produto de proba', en: 'Test product' },
  icon: 'https://example.test/icon.svg',
  license: 'MIT',
  website: 'https://example.test/',
  version: '1.2.3',
  tag: 'v1.2.3',
  publishedAt: '2026-03-05T10:00:00Z',
  releaseUrl: 'https://example.test/releases/v1.2.3',
  platforms: {
    'linux-x64': [
      {
        type: 'appimage',
        asset: {
          name: 'demo.AppImage',
          url: 'https://example.test/demo.AppImage',
          size: 1_500_000,
          sha256: 'ab'.repeat(32),
        },
      },
      {
        type: 'script',
        instructions: { es: 'Ejecuta el guion', gl: 'Executa o guión', en: 'Run the script' },
      },
    ],
    'windows-x64': [
      {
        type: 'nsis',
        asset: { name: 'demo-setup.exe', url: 'https://example.test/demo-setup.exe', size: 2000 },
      },
    ],
  },
};

export const catalog: Catalog = {
  schemaVersion: 1,
  beta: true,
  generatedAt: '2026-03-05T10:00:00Z',
  products: [product],
};
