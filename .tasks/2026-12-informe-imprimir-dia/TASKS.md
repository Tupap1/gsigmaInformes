# Tareas

- [x] **T1** Ticket HTML + impresión por iframe (`src/lib/print.ts`). Test: prueba en Chromium, `print()` invocado desde el iframe con el contenido esperado y datos escapados
- [x] **T2** Fecha del día en hora local por defecto. Test: con el reloj fijado a las 20:30 de Bogotá, las fechas muestran 2026-12-16 (no 2026-12-17)
- [x] **T3** Botones "Generar e imprimir" / "Imprimir ticket" / "Guardar PDF". Test: la precarga no imprime; cada botón imprime una vez
- [ ] **T4** Probar la impresión real en el POS (WebView2 + impresora térmica) después de publicar v0.5.2
