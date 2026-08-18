# Gsigma Informes Recicladora — Sistema POS y Gestión de Compras para Centros de Reciclaje

> **Repositorio GitHub:** `https://github.com/Tupap1/gsigmaInformes`  
> **Visibilidad:** Public  
> **Carpeta Local:** `C:\Proyectos\InformesRecicladora`  
> **Estado:** Producción / Versión `v0.5.0` (Migración a Tauri Completada)  

---

## Overview

**Gsigma Informes Recicladora** es una aplicación de escritorio de alto rendimiento diseñada para la operación diaria y control financiero de empresas y bodegas de reciclaje de chatarra, metales y materiales reciclables. 

Resuelve la complejidad del pesaje en báscula, la compra de material a recicladores y proveedores informales con retenciones y liquidaciones inmediatas, el control de inventario de materiales clasificados y la generación de reportes operativos cumpliendo la normativa fiscal local (parametrizado por defecto para Colombia: Valledupar, Cesar).

---

## Architecture

Aplicación de escritorio moderna construida sobre **Tauri v1/v2 y SvelteKit**:

```
 ┌────────────────────────────────────────────────────────┐
 │            Tauri Desktop App (Windows / Cross)         │
 │  ┌─────────────────────────┐  ┌─────────────────────┐  │
 │  │  Frontend SvelteKit     │  │  Backend Tauri/Rust │  │
 │  │  - Interfaz de Pesaje   │◄─┼─► Comandos Rust     │  │
 │  │  - Liquidación Compras  │  │  Acceso Nativo OS   │  │
 │  │  - Formularios Rápidos  │  │  Báscula Serial/USB │  │
 │  └─────────────────────────┘  └──────────┬──────────┘  │
 └──────────────────────────────────────────┼─────────────┘
                                            │ SQL Connection
                                            ▼
 ┌────────────────────────────────────────────────────────┐
 │            Base de Datos (MySQL / MariaDB / SQLite)    │
 └────────────────────────────────────────────────────────┘
```

### Decisiones de Diseño Clave:
1. **Migración Arquitectónica a Tauri:** Transición desde soluciones pesadas hacia Tauri (Rust) para garantizar inicio instantáneo (< 1s), consumo de memoria mínimo (< 60MB RAM) e interacción nativa con puertos seriales de básculas.
2. **Formularios de Captura Ultrarrápidos:** Interfaz en SvelteKit diseñada para digitadores de báscula operando exclusivamente con teclado numérico y atajos sin ratón.
3. **Parametrización Regional por Defecto:** Configuración automática de país (CO), departamento (Cesar - 20) y municipio (Valledupar - 20001) para agilizar el registro masivo de proveedores.

---

## Tech Stack

### Dependencias Principales (confirmadas en `package.json`)
- **Framework UI:** SvelteKit (`@sveltejs/kit` `^2.0.0`, `svelte` `^4.2.7`)
- **Desktop Runtime:** `@tauri-apps/api` `^1.5.0`, `@tauri-apps/cli` `^1.5.0`
- **Lenguaje Core Backend:** Rust (en `src-tauri/`)
- **Estilos & UI:** Tailwind CSS `^3.4.0`, PostCSS, Lucide Svelte `^0.300.0`
- **Build & Bundling:** Vite `^5.0.0`, `svelte-check` `^3.6.0`, TypeScript `^5.0.0`
- **Infraestructura:** Docker (`docker-compose.yml`, `db-init/`)

---

## Key Features

- **Módulo de Pesaje y Liquidación de Compras:** Registro de peso bruto, tara y peso neto de materiales (chatarra, cobre, aluminio, cartón, plástico) con cálculo automático del valor a pagar.
- **Gestión de Proveedores y Recicladores:** Base de datos de proveedores con documento, retenciones aplicables y geolocalización.
- **Control de Inventario de Materiales:** Entradas por compras, mermas de procesamiento y salidas consolidadas hacia fundidoras.
- **Impresión de Comprobantes de Pago:** Generación de tiquetes de báscula en impresoras térmicas.
- **Reportes de Rentabilidad y Auditoría:** Informes diarios y mensuales de toneladas compradas, costo promedio por kilo y desembolsos de caja.

---

## Setup & Run

### Requisitos Previos
- Node.js `18+`
- Rust y Cargo instalados
- Base de datos MySQL / MariaDB (o contenedor Docker provisto)

### Ejecutar con Docker la Base de Datos
```bash
docker compose up -d
```

### Desarrollo con Tauri
```bash
# Instalar dependencias del frontend
npm install

# Iniciar aplicación en modo desarrollo Tauri
npm run tauri dev
```

### Compilar Instalador de Producción
```bash
npm run tauri build
```

---

## Status

- **Fase Actual:** Producción / Versión estable `v0.5.0`.
- **Evidencia en Código:** Plan de migración a Tauri documentado en `.tasks/2026-07-migrate-to-tauri/PLAN.md`, análisis de base de datos en `DATABASE_ANALYSIS.md` y commits de parametrización regional para clientes en Colombia.
