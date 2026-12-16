# Informe: imprimir con vista previa y fecha del día — Requisitos

## Pedido del dueño (2026-12-16)
1. Que el informe se mande a imprimir directamente, con vista previa antes de imprimir. Antes solo se podía guardar como PDF con el diálogo de "Guardar como".
2. Que las fechas por defecto sean las del día, no el mes en curso.

## Requisitos
- R1: El botón "Generar e imprimir" consulta el rango y abre el diálogo de impresión de Windows (WebView2), que trae vista previa y selección de impresora. Si no hay compras, avisa y no imprime.
- R2: El botón "Imprimir ticket" vuelve a abrir la impresión del informe ya generado.
- R3: El ticket impreso tiene el mismo contenido que el PDF: encabezado, período, tabla PAS / material / cantidad / total / CPP y totales. Mide máximo 72 mm de ancho, para impresora térmica de 80 mm.
- R4: Se conserva "Guardar PDF".
- R5: Fecha inicio y fecha fin por defecto = hoy, en hora local (no UTC). La precarga al abrir la pantalla no imprime.
