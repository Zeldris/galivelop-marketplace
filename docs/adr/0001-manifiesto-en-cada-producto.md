# El manifiesto vive en cada producto, no en el marketplace

Cada repo de producto publica su `galivelop-product.json` y el marketplace solo guarda la lista de repos y recoge los
manifiestos en el tag de su última release. Se descartó un catálogo escrito a mano aquí porque se desfasaría de cada
release; el precio es que cambiar el formato del manifiesto obliga a tocar todos los repos de producto, así que el
esquema se versiona y solo se amplía sin romper.
