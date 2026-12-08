# GUIse: config-driven terminal launcher (plan v3)

Tauri 2 desktop app (Rust backend, TypeScript UI, xterm.js, portable-pty). Scaffolded directly in this folder, no subfolder. Every button, tab, menu, section, and settings page comes from JSON configs in a folder (default `configs/` next to the exe, movable, for example to OneDrive). Dashboard layout is computed by a pure Rust module that is unit-tested.

## Requirements (collected so far)

- Terminals: embedded tabs. A tab holds one terminal, or a group of subtabs (one terminal each).
- Config folder is read recursively. Each config is one JSON file. Subfolders group configs with their scripts.
- Right-click menu per config: Edit (default, can be disabled) and Refresh (default for multi-option configs). Custom items are name plus action. `none`, `false`, or `0` disables a default item.
- Settings page: left list of settings tabs, collapsible sections, fields with `get` and `set` commands, optional save (per field, per section, or global). Built-in "GUIse settings" tab holds app behavior and one field per UI color.
- Multi-option buttons: ordered options; each option except the last has a condition; the first true condition wins.
- Icons: bundled icon names, emoji, or image files by path (scaled to fit).
- Sections defined in `guise.sections.json`. Priority within a section. `Others` always last.
- Layout: absolute columns, hidden empty rows, overflow wrap, compaction, equal-spacing sections, global `maxColumns` and button size settings.

## Config shapes (JSON, one file per config)

- **Common:** `id` (optional, unique; defaults to relative path), `section`, `priority` (lower first), `row` and `col` (1-based, optional), `icon`, `color`.
- **Icons:** a path ending in .png, .jpg, .webp, .svg, or .ico loads the file (relative to the config's folder), scaled to fit the slot, aspect ratio kept. Other strings are bundled icon names or emoji.
- **Button:** `name`, plus either one `run` or `options`. Each option except the last has `when` (`command` plus `exitCode`, `stdoutEquals`, or `stdoutContains`) and sets its own label, icon, color, and run.
- **Run:** `command`, `cwd`, `env`, `target` (new tab or named existing tab), `onClose` (`"kill"` default, or `"keep"`).
- **Tab:** `name`, `icon`, `color`, and either one terminal or `subtabs`.
- **Subtab nodes:** `{ "ref": "<id or relative path>" }` (id first, then path with or without .json), or an inline terminal definition.
- **contextMenu:** `edit`, `refresh`, `items` (name, action, target).
- **Settings config:** `type: "settings"`, tabs in a left list, collapsible sections, fields with `name`, `get`, `set`, optional `save`.
- **`guise.sections.json`** (config root):

```json
{
  "sections": [
    { "name": "Servers" },
    { "name": "Tools", "equalSpacing": true }
  ]
}
```

Plain strings are also accepted as section names.

## GUIse settings (app-level)

- `maxColumns` (default 4), `buttonWidth`, `buttonHeight`, `gap`.
- `configFolder` (default `configs`), stored in `GUIse.settings.json` next to the exe. Not read as a config.
- Folder picker and a "Move configs" action (copies the folder, switches the setting, keeps originals).
- One field per UI color, applied as CSS variables.

## Section order

1. Listed sections, in file order.
2. Unknown section names, in first-seen order.
3. `Others` (configs with no section), always last.

Empty sections are hidden.

## Layout algorithm (per section, `layout.rs`)

1. Sort buttons by priority (missing priority goes last, in load order).
2. Group explicitly placed buttons (`row` set) by row, sorted by `col` (missing `col` means column 1).
3. If a row has more than `maxColumns` buttons, the extras wrap to a new row directly below, starting at column 1, keeping order.
4. A chunk with any column greater than `maxColumns` is compacted to columns 1..n, dropping gaps.
5. Otherwise the chunk keeps its columns. A lone button at column 3 leaves columns 1 and 2 empty.
6. Unplaced buttons (no `row`) take the first free cell, scanning rows top to bottom and columns left to right, never beyond `maxColumns`. A button with `col` but no `row` uses the first row where that column is free.
7. Rows with no buttons are not rendered. Blank columns inside a rendered row stay as space.
8. Equal-spacing sections ignore `row` and `col`. Buttons in priority order fill rows of up to `maxColumns`, each row centered with even gaps, fixed size.

## Steps

0. **Machine check (do first).**
   - 0a. Verify Node.js LTS (20+) with npm, Rust on the stable MSVC toolchain, Visual Studio Build Tools with the "Desktop development with C++" workload and Windows SDK, and the WebView2 runtime (registry key `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`). Git is optional.
   - 0b. Check with `node -v`, `npm -v`, `rustc -V`, `cargo -V`, and `rustup show active-toolchain` (must show msvc). Install missing items with winget.
   - 0c. Outside the repo, in `%TEMP%\guise-smoke`, scaffold a Tauri 2 hello-world. Run `npm run tauri dev`, then `npm run tauri build`, then `cargo add portable-pty` to confirm it compiles. Delete the temp folder afterwards.
   - 0d. Proceed only if 0c passes.
1. Scaffold Tauri 2 in the repo root (vanilla TypeScript and Vite). Shell with a left bar (Dashboard, Settings) and a top tab bar. *Depends on 0.*
2. Config system in Rust: recursive scan, serde schema, sections loader (string or object entries), per-file validation errors, duplicate id detection, file watcher, `GUIse.settings.json` loader. *Depends on 1.*
3. `layout.rs`: pure placement and section-order functions, no I/O, unit-tested. *Depends on 2.*
4. Terminal engine in Rust: portable-pty (ConPTY on Windows), output streamed to xterm.js, resize and write, kill or keep on close. *Parallel with 2 and 3.*
5. Tabs UI: one terminal or a group of subtabs, `ref` resolution, inline nodes, names, icons, colors. *Depends on 4.*
6. Icon loader: scaled image files, bundled icon names, emoji fallback. *Parallel with 5.*
7. Dashboard: renders sections from the layout module, sized from `buttonWidth`, `buttonHeight`, `gap`. Multi-option buttons evaluate `when` commands in the background with a 5 s timeout and show the first true option. *Depends on 3, 5, 6.*
8. Right-click menu: Edit (opens config in a tab, Save and Save As, live reload), Refresh, custom items. Each can be disabled or overridden. *Depends on 7.*
9. Settings page: collapsible sections, field types text, number, toggle, select, with per-field, per-section, and global save. Built-in "GUIse settings" tab. *Depends on 2; parallel with 7 and 8.*
10. Packaging: NSIS installer, portable exe, bundled icons, `configs/` next to the exe. *Depends on 1 to 9.*
11. README: install steps, verified toolchain versions, config reference, layout rules. *Parallel with 10.*

## Relevant files (to create)

- `src-tauri\src\layout.rs`, `config.rs`, `terminal.rs`, `runner.rs`, `settings.rs`
- `src\main.ts`, `dashboard.ts`, `tabs.ts`, `settings.ts`, `contextMenu.ts`, `icons.ts`, `theme.css`
- `configs\examples\`: examples for sections, equal spacing, column gaps, overflow, `ref`, inline nodes, settings page
- `README.md` (exists, currently only a title)

## Verification

1. `cargo test` for layout:
   - a lone button at column 3 leaves columns 1 and 2 empty;
   - empty rows are not rendered;
   - a column beyond `maxColumns` compacts the chunk;
   - more than `maxColumns` buttons overflow to the next row;
   - unplaced buttons fill the first free cell;
   - equal spacing ignores `col` and wraps at `maxColumns`.
2. `cargo test` for config: parsing, validation errors, `ref` resolution (id, path, missing), conditions (exit code, equals, contains, fallback), section order, priority tie-breaks.
3. Launch with the examples and compare the grid with the layout cases.
4. Change `maxColumns` and button size in settings; the grid updates without restart.
5. A PNG and an SVG icon scale to fit.
6. A multi-option button flips its label after Refresh when the script output changes.
7. Three subtab shells: `"kill"` leaves no orphan processes; `"keep"` leaves the process running.
8. Edit with Save, Save As, and live reload. Setting Edit to `false` removes it.
9. Per-field, per-section, and global save each pass the value to `set`.
10. Move configs to a second folder, restart, and confirm they load.
11. Cold start under about 500 ms; RAM with 10 terminal tabs recorded.
12. Run the portable exe from a folder with `configs/` beside it.

## Decisions

- Configs are JSON. Relative paths (icons, `ref`, `cwd`) resolve from the config's folder.
- Missing `priority` goes after prioritized configs, in load order.
- Conditions time out after 5 s and count as false. Command output is trimmed.
- Layout settings are global. Only equal spacing is set per section.
- Out of scope for v1: SSH, session restore, plugins, drag-and-drop layout editing.

## Open considerations

1. Overflow buttons: wrap to column 1 of the next row (current rule), or keep their column numbers where possible.
2. Moving configs: copy and keep originals (recommended), or move and delete.
3. Sections file name: `guise.sections.json` is proposed.
4. Condition commands run without a visible terminal, so scripts that need interactive input should not be conditions.
