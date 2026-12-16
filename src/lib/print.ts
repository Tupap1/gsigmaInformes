import type { CompraAcumulada } from './api';

// Impresión directa del ticket de "Compras Acumuladas".
// Se arma el ticket en HTML dentro de un iframe oculto y se llama a print():
// WebView2 (Windows) abre su diálogo de impresión con vista previa, donde se
// elige la impresora (térmica de 80 mm u otra) antes de imprimir.

function formatCurrency(val: number): string {
  return val.toLocaleString('es-CO', { minimumFractionDigits: 0, maximumFractionDigits: 0 });
}

function formatNumber(val: number): string {
  return val.toLocaleString('es-CO', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

/** HTML completo del ticket (mismo contenido que el PDF exportado). */
export function buildTicketHtml(startDate: string, endDate: string, compras: CompraAcumulada[]): string {
  const totalCantidad = compras.reduce((sum, item) => sum + item.cantidad, 0);
  const totalDinero = compras.reduce((sum, item) => sum + item.total, 0);
  const periodo = startDate === endDate ? startDate : `${startDate} a ${endDate}`;

  const filas = compras.length
    ? compras
        .map(
          (item) => `
        <tr>
          <td class="code">${escapeHtml(item.pas)}</td>
          <td>${escapeHtml(item.nombre.toUpperCase())}</td>
          <td class="num">${formatNumber(item.cantidad)}</td>
          <td class="num">$${formatCurrency(item.total)}</td>
          <td class="num">$${formatCurrency(item.costoPromedio)}</td>
        </tr>`
        )
        .join('')
    : `<tr><td colspan="5" class="empty">Sin compras en el período</td></tr>`;

  return `<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8" />
<title>Compras Acumuladas ${escapeHtml(periodo)}</title>
<style>
  @page { margin: 3mm; }
  * { box-sizing: border-box; }
  html, body { margin: 0; padding: 0; background: #fff; color: #000; }
  body { font-family: Arial, Helvetica, sans-serif; }
  .ticket { width: 100%; max-width: 72mm; }
  h1 { font-size: 14pt; text-align: center; margin: 0 0 2pt; }
  h2 { font-size: 10pt; text-align: center; margin: 0 0 2pt; }
  .periodo { font-size: 9pt; text-align: center; margin: 0 0 10pt; }
  h3 { font-size: 9.5pt; margin: 6pt 0 4pt; }
  table { width: 100%; border-collapse: collapse; font-size: 8pt; }
  th { font-size: 7.5pt; text-align: left; padding: 2pt 1.5pt; border-top: 1px solid #000; border-bottom: 1px solid #000; }
  td { padding: 2.5pt 1.5pt; border-bottom: 0.5px dotted #777; vertical-align: top; }
  .num { text-align: right; white-space: nowrap; }
  .code { white-space: nowrap; }
  tfoot td { font-size: 9pt; font-weight: bold; border-top: 1px solid #000; border-bottom: 1px solid #000; }
  .empty { text-align: center; padding: 8pt 0; }
</style>
</head>
<body>
  <div class="ticket">
    <h1>RECICLADORA BOYACÁ</h1>
    <h2>INFORME DE COMPRAS ACUMULADAS</h2>
    <p class="periodo">Período: ${escapeHtml(periodo)}</p>
    <h3>RESUMEN DE MATERIALES</h3>
    <table>
      <thead>
        <tr>
          <th>PAS</th>
          <th>MATERIAL</th>
          <th class="num">CANTIDAD</th>
          <th class="num">TOTAL</th>
          <th class="num">CPP</th>
        </tr>
      </thead>
      <tbody>${filas}
      </tbody>
      <tfoot>
        <tr>
          <td colspan="2">TOTALES</td>
          <td class="num">${formatNumber(totalCantidad)}</td>
          <td class="num">$${formatCurrency(totalDinero)}</td>
          <td></td>
        </tr>
      </tfoot>
    </table>
  </div>
</body>
</html>`;
}

const FRAME_ID = 'ticket-print-frame';

/** Abre el diálogo de impresión (con vista previa) para el ticket del informe. */
export function printReportTicket(startDate: string, endDate: string, compras: CompraAcumulada[]): Promise<void> {
  document.getElementById(FRAME_ID)?.remove();

  const frame = document.createElement('iframe');
  frame.id = FRAME_ID;
  frame.setAttribute('aria-hidden', 'true');
  frame.style.position = 'fixed';
  frame.style.right = '0';
  frame.style.bottom = '0';
  frame.style.width = '0';
  frame.style.height = '0';
  frame.style.border = '0';
  frame.style.visibility = 'hidden';

  return new Promise((resolve, reject) => {
    frame.onload = () => {
      const win = frame.contentWindow;
      if (!win) {
        frame.remove();
        reject(new Error('No se pudo preparar la vista de impresión.'));
        return;
      }
      // El iframe se elimina al cerrar el diálogo (o al abrir la próxima impresión).
      win.addEventListener('afterprint', () => setTimeout(() => frame.remove(), 500));
      try {
        win.focus();
        win.print();
        resolve();
      } catch (e) {
        frame.remove();
        reject(e);
      }
    };
    frame.srcdoc = buildTicketHtml(startDate, endDate, compras);
    document.body.appendChild(frame);
  });
}
