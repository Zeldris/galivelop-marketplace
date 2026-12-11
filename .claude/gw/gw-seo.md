# Nota de gw-seo

Build command: npm run build
Build dir: dist
Site: https://zeldris.github.io/galivelop-marketplace/ (variable `SITE_URL`; en Pages la da el workflow)
Languages: es,gl,en
Generator: `src/seo/` (`pages.ts` escribe el `<head>`, el sitemap y `robots.txt`; `title.ts`, los títulos) y
`src/i18n/texts.ts` (los textos)

Comando (dentro de `npm run check`):
`python3 .claude/skills/gw-seo/scripts/check_seo.py dist --langs es,gl,en`

La web cuelga de una ruta de `zeldris.github.io`: los buscadores solo leen el `robots.txt` de la raíz del dominio, así
que el de este sitio no les llega (el sitemap se da de alta a mano en Search Console o Bing) salvo con dominio propio.
