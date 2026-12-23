# Neri Monitor

**A system monitor for Linux that explains what it shows**, in the look of the [Neri desktop](https://github.com/HamzaAkramv15/neri). One program, `neri-monitor`, drawn with `neri-px` (the Neri renderer): no GUI toolkit, about 12 MB.

It answers the questions people actually have: *Is my computer okay? What is using it? Why is it slow? What happened last night?* It gives plain words and what to do.

Pictures of every page, without a window: `neri-monitor shot -o DIR [--lang en|ru|pt-BR] [--theme light] [PAGE...]`.

## Pages

- **Overview.** A verdict, the four resource tiles (speed, memory, storage, internet), a **Why?** on each that opens the matching investigation, the busiest programs, and the Neri desktop's own state on a Neri desktop.
- **Health.** What the Neri desktop says about itself.
- **Processes.** Programs folded into applications or one by one, filtered by what a process *is* (app, system and services, app helpers, command line), sorted by processor, memory or name. The class comes from evidence (the kernel, the systemd control group, a known-program table, and only then the file's place) and says how sure it is. Actions: end, pause, resume, lower priority, force end, on one process at a time; a policy refuses PID 1, this monitor, the session's critical components and other users' processes, and says why.
- **Performance.** Processor (per core), Memory (one shared "is memory a problem" definition: programs waiting, sustained swap traffic, almost nothing left; occupied swap counts for nothing), Graphics (every device by name, a sleeping or switched-off card is a normal state, never woken to be read), Storage, Network, Power & heat.
- **Details.** Every reading with where it comes from; a missing reading shows why, never a zero.
- **Timeline.** A reading over time and the events on the same axis.
- **Investigate.** Eight investigations (slow, hot, battery, memory, disk, start-up, network, crashes). Each answer shows what was measured, likely causes, what was ruled out, what to do and what it cannot see. "Nothing found" and "cannot tell" are answers.
- **Startup & Services.** What starts by itself. Your own autostart entries and user services can be turned off and on after a confirm that says exactly what will happen; the system's are only explained. Failed services are explained.
- **Storage, Network.** Volumes, drive health, who is writing; the connection, who uses the internet, open connections.
- **Cleanup.** Scans the home folder for big files, copies of one file and caches. Nothing is deleted: the selection goes to the Trash after a confirm.
- **History.** One switch decides whether a history is kept (off by default, local only). Charts with lowest, average and highest, slow moments with their cause, busiest programs, crashes and the last restart. `neri-monitor --collect` is the background recorder (an optional systemd user service) that keeps recording while the window is closed.
- **Check-up.** The computer's checks worst first, with what was measured, what is normal, what to do and where each number came from.
- **Settings.** Recording, how long to keep the history, export as CSV, forget everything.

## Languages

English, Russian and Brazilian Portuguese, on the language the desktop is set to (the same choice every Neri program uses). The tables are `core/src/i18n_ru.rs` and `core/src/i18n_pt_br.rs`. `neri-monitor shot --audit --lang ru` lists the labels that have no translation. Readings' own names from the collectors (for example "Fastest core now") and some hardware texts are still English.

Not carried over from the old toolkit window: the beginner / technical / advanced levels, text search in the lists, the printable report, the glossary window and the "Show me in …" links. They are tracked in [`docs/PX-MIGRATION.md`](docs/PX-MIGRATION.md).

## Install

```sh
./install.sh            # builds with cargo and installs ~/.local/bin/neri-monitor and the launcher entry
./install.sh --uninstall
```

Requires Rust to build. At run time it uses `/proc`, `/sys`, `ss`, `systemctl`, `coredumpctl` and the journal; `nvidia-smi` for an NVIDIA card that is awake; `smartctl` (optional) for drive health. Nothing needs root; what would, says so.

## How it stays light

The numbers below were measured on the old window and have not been re-measured on this one. At rest the monitor used about 1.4 % of one core, and its memory grew by roughly 3 MB in ten minutes. The window reads its numbers every few seconds and does no work for pages you are not on. The recorder's pass over the real machine is tested to stay under 25 ms (`core/src/recorder.rs`, test `cost`), and the background recorder passes once a minute. Per-process classification reads one file per new process and is remembered for as long as the process lives.

## Honest limits

- Linux does not report network speed per application or energy per process without privileges. This is said once on the page, not worked around.
- A drive's health (S.M.A.R.T.), the processor's own power and the memory modules' type and speed need an administrator. The page says so and shows the command to run yourself.
- Intel graphics load is an estimate from idle residency; AMD and NVIDIA numbers come from the driver and `nvidia-smi`.
- The process class is inferred, and marked with a `?`, when the system gives no stronger evidence; where nothing is known it says Unknown.
- Not tested with a real screen reader (Orca) or on a discharging battery; the accessibility tree is covered by a test, the battery cost is not measured.
- Developed and tested on Fedora with an Intel laptop and a hybrid-graphics machine whose dedicated card is switched off by the firmware. AMD and an awake NVIDIA card are covered by tests on fake sysfs trees, not by hardware.

## Development

```sh
cargo test --release --offline --workspace   # core and the window (a headless drive clicks the pages through the same path the window uses)
cargo build --release --offline
```

- `core/` is the data and logic with no UI: collectors read files through a root so tests can use fake trees, a SQLite history, the shared memory interpretation, the investigations, the process classifier, and the view logic both a window and a test can use (`words`, `proclist`, `startview`, `checkup`, `perfview`, `ioview`, `cleanview`, `histview`).
- `src/` is the window: `model.rs` (state, sidebar, clicks), `pages.rs` (one function per page), `kit.rs` (cards, bars, charts, tiles), `app.rs` (Wayland).
- Docs: [`docs/PX-MIGRATION.md`](docs/PX-MIGRATION.md) (the move from the old toolkit window), [`docs/UX-AUDIT.md`](docs/UX-AUDIT.md), [`docs/PHASE3.md`](docs/PHASE3.md), [`docs/NOTIFICATIONS.md`](docs/NOTIFICATIONS.md), [`docs/PHASE2.md`](docs/PHASE2.md), [`docs/AUDIT.md`](docs/AUDIT.md) (the earlier audits; they describe the old window).

## Credit and licence

A fork of [TaskLens](https://github.com/ahmedido8090-art/TaskLens), an Operating Systems course project by Ahmed and friends (its original README is kept in [`docs/UPSTREAM-README.md`](docs/UPSTREAM-README.md)). The upstream repository carries no licence file, so the original code stays the property of its authors; this fork is published with their knowledge. The fonts come from `neri-px` (Tiny5, SIL OFL).

