# Gsigma Informes

Reporting desktop app for the Gsigma retail/POS ecosystem — turns raw sales and inventory data into the reports store owners actually need (no manual spreadsheet wrangling).

## Stack
- **SvelteKit + Tauri** — desktop app with a web-grade UI and native packaging
- **Docker Compose** — local dev environment with its own DB init scripts (`db-init/`)
- Documented data model (`DATABASE_ANALYSIS.md`) before building on top of an existing production schema, instead of guessing at it

## Notes
Built against a live production database owned by a third party, so schema changes always start with tracing the existing data model first — see `DATABASE_ANALYSIS.md`.
