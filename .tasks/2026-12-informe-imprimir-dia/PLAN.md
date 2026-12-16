# Plan — Informe: imprimir con vista previa y fecha del día

- `src/lib/print.ts` (nuevo):
  - `buildTicketHtml` arma el ticket en HTML, con los datos escapados.
  - `printReportTicket` lo carga en un iframe oculto y llama a `print()`. En Windows (WebView2), `window.print()` abre el diálogo nativo con vista previa.
- `src/routes/informes/+page.svelte`:
  - Fecha local de hoy por defecto.
  - `generateReport(imprimir)`.
  - Botones "Generar e imprimir", "Imprimir ticket" y "Guardar PDF".
- Sin cambios en Rust ni en la BD.
- Verificación:
  - `npm run check` sin errores nuevos y `npm run build`.
  - Prueba en Chromium con el backend de Tauri simulado: fechas por defecto a las 20:30 de Bogotá, `print()` llamado desde el iframe y contenido del ticket.
