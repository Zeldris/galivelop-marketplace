# Changelog

## Unreleased

- SEO and link previews: every home and product address is a page of its own, with title, description, Open Graph,
  sitemap and `robots.txt`.
- Guide for product authors: manifest, downloads and `SHA256SUMS` (`docs/authors-guide.md`).

## 0.1.0 (2026-12-11), beta

First version.

- Product manifest: each product describes itself in its own repository, checked against a JSON schema.
- Catalog generator: reads each product's latest stable release, its downloads and `SHA256SUMS`, and keeps the last
  good entry when a product fails.
- Page: product list and detail, platform detection, Spanish, Galician and English, Galivelop brand.
- GitHub Pages workflow: rebuilds the catalog daily and on demand.
