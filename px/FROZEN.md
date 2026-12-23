# px/ is the future front-end (no longer frozen, 2026-12-23)

The owner decided to retire the egui front-end (`src/`) and ship this one under the name `neri-monitor`. New pages are drawn here, from `core/` (data and logic) and the language tables in `core/src/i18n_*.rs`. See `docs/PX-MIGRATION.md` for what is drawn, what is not, and the order of work. `src/` receives only fixes that keep it working until every page exists here.
