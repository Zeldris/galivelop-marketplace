# Marca del marketplace

La hoja canónica es la del Portal:
[`docs/marca.md` de Portal-Galivelop](https://github.com/Zeldris/Portal-Galivelop/blob/main/docs/marca.md). Carácter,
tipografía, paleta, retícula, reglas y lo prohibido se toman de ella; aquí no se repiten.

## Qué se copia

Copias byte a byte, que no se editan a mano (un test falla si cambian): un cambio se hace en el Portal y se trae.

| Aquí | En el Portal |
|---|---|
| `src/styles/portal/base.css` | `src/estilos/base.css` |
| `src/styles/portal/tokens.json` | `front/tokens.json` |
| `public/brand/gv-logo.svg` | `public/marca/gv-logo.svg` |
| `public/brand/gv-logo-512.png` | `public/marca/gv-logo-512.png` |

El commit del Portal del que salen y el hash de cada archivo están en
[`src/brand/portal-stamp.json`](../src/brand/portal-stamp.json), que es la referencia. Las fuentes no se copian: son los
mismos paquetes `@fontsource-variable` que usa el Portal.

## Sincronizar y comprobar

- `npm run brand:sync` copia desde `../Portal-Galivelop` en `origin/main` (solo lo lee; haz antes `git fetch` allí).
  Otro checkout o ref: `npm run brand:sync -- --portal <ruta> --ref <ref>`.
- `npm run brand:check` compara el `main` publicado del Portal con el sello. Va dentro de `npm run check` y solo avisa:
  ni la deriva ni un fallo de red rompen el build.
- `src/styles/brand-rules.test.ts` aplica las reglas mecánicas de la marca a todas las hojas `.css` de `src/`. Una línea
  se las salta con `/* marca: permitido, <motivo> */` en la anterior.

## Propio del marketplace

La página sigue la composición del Portal (cabecera, tarjetas de producto, cabeza de producto y descargas) con sus
nombres de clase, escrita en [`src/styles/marketplace.css`](../src/styles/marketplace.css). Lo que el Portal no tiene:

- **Distintivo «Beta»** en la cabecera: monoespaciada en mayúsculas, tinte celeste y borde de 1 px del celeste hondo.
- **Ficha de cada descarga:** tamaño, SHA-256 (se parte en líneas) e instrucciones, como lista de datos.
