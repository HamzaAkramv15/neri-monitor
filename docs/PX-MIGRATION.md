# Moving to one front-end (the Neri look) - DONE 2026-12-23: the old window is removed

Decision (owner, 2026-12-22): the egui front-end (`src/`, crate `neri-monitor`) is retired. The front-end drawn with neri-px (`px/`, crate `neri-monitor-px`) becomes the only app and takes the name `neri-monitor`. This file is the comparison and the order of work. Work is in small steps; the installed app is never changed until the new one covers every page.

## What each front-end has (2026-12-23)

| Page | egui (`src/ui/`) | px (`px/src/pages.rs`) | Gap |
|---|---|---|---|
| Overview | 564 lines: verdict + reasons, 4 tiles with "Why?", sparklines, top programs linking to Processes, Neri desktop findings card, 3 views | DONE in step 3: verdict sentence and memory colour from `core::words`, tiles, top programs, desktop line; en/ru/pt-BR | levels 2 and 3, "Why?" per tile (DONE), links into Processes |
| Health (Check-up) | 511: checks, desktop findings with doctor rows, snooze, snapshots, report export, "Show me in" | Health (desktop findings) is still basic; the computer's Check-up (tab Diagnostics) is DONE: verdict, worst first, measured/normal, steps, evidence | doctor rows, snooze, restore, report export, "Show me", changes since yesterday |
| Processes | 1200: grouped/flat table, search, sort, class filters (app/system/service/helper/CLI/unknown), classification evidence, package owner, lineage, PSS, I/O, columns by level, actions with a policy | DONE in step 3: applications or one by one, class chips, sort, class and evidence in the card, 5 actions (one process at a time) with the policy; en/ru/pt-BR | text search, per-column sort, package owner, lineage, I/O, per-process history |
| Performance | 493 + Graphics 265: six tabs (CPU per core, memory, graphics, storage, network, power and heat) | DONE (2026-12-23): six tabs, per-core, graphics devices with sleeping-card words, drives, interfaces, power and heat; en/ru/pt-BR | per-program graphics and network use, line charts for every reading |
| Details | 161: every reading with id and source | list | filter by group |
| Timeline | 276: what changed, events on one axis | list of changes | axis chart |
| Investigate | 379: eight investigations, answer with evidence, ruled out, confidence | ask + answer cards, translated labels | answer sentences from `core::investigate` are English only; "Why?" per Overview tile done |
| Startup | 543: autostart and services, why each starts, switch on/off with confirm | DONE: chips (failed, apps, services, system, all), detail, turn off/on with a confirm through `core::startctl` | search box, sorting, log reader, restart of a failed service |
| Storage | 232 | not drawn | whole page |
| Network | 345 + endpoints | not drawn | whole page |
| Hardware | 64 | list | small |
| Cleanup | 753: duplicates, old files, confirm dialog | not drawn | whole page (also needs the scan state machine) |
| History | 391: charts, lowest/average/highest, episodes, crashes, record switch | settings only (record switch, keep days, export, forget) | charts |
| Diagnostics | 691: all checks, readings and where each comes from | not drawn | whole page |
| Settings (prefs) | 147 | record switch, keep days | host for the network test |
| Glossary window, 3 views (1 2 3), gauges, line charts, tables | `widgets.rs`, `table.rs`, `glossary.rs` | `kit.rs` has cards, bars and rows; no table, no line chart, no glossary | widgets |
| Languages | English keys + ru and pt-BR tables (`i18n*.rs`, 930 entries each) | Overview and Processes translated (`ui.tr` is the core table); other pages still English | translate each page as it is brought up |
| Screen reader names, keyboard | egui accesskit | `a11y` feature of neri-px | check per page |

`--collect` (the background recorder) lives in `src/main.rs`; px must take it over before the egui crate goes.

## Order of work

1. This comparison. 2. Move non-UI logic into `core/` (language tables and `tr`, verdict sentence, memory verdict, load words, first sentence, date helpers), with tests. 3. px pages: Overview and Processes first, then Performance, Health, Startup, History, the rest. Each page gets an offscreen picture (`neri-monitor-px shot -o DIR`) in en, ru and pt-BR, and a test for its data. 4. Only when every page is drawn: rename px to `neri-monitor`, remove `src/` and eframe, update `install.sh` and `packaging/`. The shell's installer and `modules.lock` still name the old pair and are changed by the main session.

## Result (2026-12-23)

Every page exists in the Neri-look window and it is now the only program, `neri-monitor` (12.6 MB; the toolkit window was 24.6 MB). The old window's crate, `eframe` and the Noto fonts are gone. Not carried over, still to do if wanted: the three levels (beginner, technical, advanced), text search in Processes and Startup, the printable report and "copy summary", the glossary, the "Show me in ..." links between pages, "what changed since yesterday", the Health page's doctor rows and snooze, a text box for the network test host, per-program network and graphics use. The background recorder `--collect` is in the same binary.
