# GUIse configuration reference

Buttons, tabs, sections, and the settings page are JSON files in the config folder. App settings live in `GUIse.settings.json` in the app data folder (`%APPDATA%\com.guise.app`).

## App settings: GUIse.settings.json

The file sits in `%APPDATA%\com.guise.app`. A file left next to the exe by an older version is read until the new one exists. It is optional. Missing values use the defaults. The settings page writes it.

```json
{
  "maxColumns": 4,
  "buttonWidth": 140,
  "buttonHeight": 90,
  "gap": 8,
  "configFolder": "",
  "colors": { "background": "#1e1e1e", "accent": "#0e639c" }
}
```

| Key | Default | Meaning |
| --- | --- | --- |
| `maxColumns` | 4 | Maximum buttons per row. Must be 1 or more. |
| `buttonWidth` | 140 | Button width in pixels. Must be 1 or more. |
| `buttonHeight` | 90 | Button height in pixels. Must be 1 or more. |
| `gap` | 8 | Space between buttons in pixels. |
| `configFolder` | (empty) | Config root. Empty, or `configs`, uses `%APPDATA%\com.guise.app\configs`, which is filled from the bundled examples the first time it is missing and never overwritten afterwards. An absolute path is used as is. Any other relative path is resolved from the exe folder (use `.\configs` for a `configs` folder beside the exe). Takes effect after restart. |
| `colors` | (none) | Optional UI colors. Keys: `background`, `foreground`, `sidebar`, `tab`, `tabActive`, `accent`, `muted`. Values: hex `#rgb` or `#rrggbb`. Unknown keys are rejected. |

An invalid settings file falls back to the defaults and reports the error.

## Config folder

- The folder is read recursively. Subfolders group configs with their scripts.
- Each config is one `.json` file. Other files are ignored.
- `guise.sections.json` in the config root is the sections file. It is not a config.
- Invalid files are skipped and reported. The other configs still load.
- A config's `id` defaults to its path relative to the config root, without `.json`, using `/`. Duplicate ids are rejected.
- Settings configs are not shown on the dashboard. They appear on the Settings page.

Each config is one of three kinds: a button (has `run` or `options`), a tab (has `terminal` or `subtabs`), or a settings page (`"type": "settings"`). A config cannot mix button and tab fields.

### Common fields (buttons and tabs)

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | string | Unique id. Used by `ref`. Defaults to the relative path. |
| `section` | string | Section name. Missing means `Others`. |
| `priority` | integer | Lower comes first. Missing goes after all prioritized configs, in load order. |
| `row` | integer, 1 or more | 1-based row. Only used by the layout rules below. |
| `col` | integer, 1 or more | 1-based column. Only used by the layout rules below. |
| `icon` | string | Image path (`.png`, `.jpg`, `.jpeg`, `.webp`, `.svg`, `.ico`), bundled name, or emoji. |
| `color` | string | Accent color for the tile or tab. |
| `contextMenu` | object | Right-click menu settings. See below. |

Image icon paths are relative to the config's folder. Absolute paths are used as is.

Bundled icon names: `terminal`, `play`, `stop`, `folder`, `refresh`, `edit`, `settings`, `globe`, `server`, `code`. Any other string is shown as an emoji.

### Button

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | string, required | Label on the tile. |
| `run` | Run | A single action. Use `run` or `options`, not both. |
| `options` | array of Option | Ordered options. The first option whose `when` holds is shown. |

An Option has these fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | string | Label. Defaults to the button's `name`. |
| `icon` | string | Icon. Defaults to the button's `icon`. |
| `color` | string | Color. Defaults to the button's `color`. |
| `when` | Condition | Required on every option except the last. The last option is the fallback and must not have `when`. |
| `run` | Run, required | The action when this option is chosen. |

A Condition has `command` and exactly one of these matchers:

| Field | Meaning |
| --- | --- |
| `command` | Shell command, run in the background. |
| `exitCode` | Holds when the command exits with this code. |
| `stdoutEquals` | Holds when the trimmed stdout equals this text. |
| `stdoutContains` | Holds when the trimmed stdout contains this text. |

Conditions time out after 5 seconds and count as false. Options are re-evaluated on Refresh.

### Run

Used by buttons, tab `terminal`, subtab nodes, and menu items.

| Field | Type | Meaning |
| --- | --- | --- |
| `command` | string, required | Typed into the shell followed by Enter. |
| `name` | string | Subtab label. Defaults to the command. |
| `cwd` | string | Working folder. A relative path resolves from the config's folder. Must exist. |
| `env` | object of strings | Extra environment variables for the shell. |
| `target` | string | Absent or `"new"` opens a new tab. Any other value names an existing tab to reuse. |
| `onClose` | `"kill"` or `"keep"` | Default `"kill"`: closing the tab ends the process. `"keep"`: the process keeps running. |
| `background` | boolean | Default `false`. `true` starts the command with no terminal and no tab; `target` and `onClose` are ignored. Buttons only: tab `terminal`, subtab nodes, and refs to such buttons reject it. |

### Tab

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | string, required | Tab title. |
| `icon`, `color` | | Same as the common fields. |
| `terminal` | Run | One terminal. Use `terminal` or `subtabs`, not both. |
| `subtabs` | array, not empty | Each node is a ref node or an inline Run (see below). |

Subtab nodes:

- Ref node: `{ "ref": "<id or path>" }`. The id is tried first, then the path, with or without `.json`. The target must be a button with a single `run` that opens a terminal (no `background`). Its relative `cwd` resolves from the target's folder.
- Inline node: a Run object. Relative paths resolve from the tab's folder.

Tabs have no Refresh menu item by default.

### contextMenu

| Field | Default | Meaning |
| --- | --- | --- |
| `edit` | `true` | Opens the config in an editor tab. `false`, `0`, or `"none"` hides it. A string sets its label. |
| `refresh` | `true` for option buttons, `false` otherwise | Re-evaluates options. Same value rules as `edit`. |
| `items` | `[]` | Custom items. Each has `name` (label, required), `action` (command, required), and `target` (`"new"` or an existing tab name). |

The editor has Save, which overwrites the file, and Save As, which creates a new file and never overwrites one. Saved changes reload live.

### Sections file: guise.sections.json

```json
{
  "sections": [
    { "name": "Servers" },
    { "name": "Tools", "equalSpacing": true }
  ]
}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `sections` | array, required | Each entry is a section name string or an object. |
| `name` | string | Unique section name. |
| `equalSpacing` | boolean, default `false` | Spread the section's buttons evenly. Ignores `row` and `col`. |

Section display order: listed sections in file order, then unknown names in first-seen order, then `Others` last. Empty sections are hidden. The file is optional.

### Settings config

The commands below are placeholders. Replace them with your own.

```json
{
  "type": "settings",
  "tabs": [
    {
      "name": "Editor",
      "sections": [
        {
          "name": "Font",
          "collapsed": false,
          "fields": [
            { "name": "Size", "get": "editor font-size", "set": "editor font-size", "type": "number", "save": "section" },
            { "name": "Theme", "get": "editor theme", "set": "editor theme", "type": "select", "options": ["dark", "light"] }
          ]
        }
      ]
    }
  ]
}
```

Settings config fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `type` | `"settings"`, required | Marks the file as a settings page. |
| `tabs` | array, required, not empty | Tabs in the left list. Each has `name` and `sections`. |
| `sections` (in a tab) | array | Each has `name`, `collapsed` (default `false`), and `fields`. |
| `name` (field) | string, required | Field label. |
| `get` | string, required | Command. Its trimmed stdout is the value. Exit code must be 0. Times out after 5 seconds. |
| `set` | string, required | Command. The new value is appended as one quoted argument. Times out after 15 seconds. The value must not contain `"`, `%`, or line breaks. |
| `type` | `text` (default), `number`, `toggle`, or `select` | Control type. |
| `options` | array of strings | Choices. Required for `select`. |
| `save` | `"field"`, `"section"`, `"global"`, or omitted | When the value is saved. |

Save modes:

- Omitted: the value is applied when changed.
- `"field"`: a Save button appears on that field.
- `"section"`: a Save section button appears in the section header.
- `"global"`: a Save all changes bar appears at the top of the page.

The built-in GUIse settings tab edits the app settings above and uses section save.

## Layout rules

The layout is computed in `src-tauri\src\layout.rs`, per section:

1. Buttons are sorted by `priority`. Missing priority goes last, in load order.
2. Buttons with `row` set are grouped by row and sorted by `col` (missing `col` means column 1).
3. A row with more than `maxColumns` buttons wraps the extras onto a new row directly below, starting at column 1, keeping their order.
4. A chunk with any column greater than `maxColumns` is compacted to columns 1 to n, dropping gaps.
5. Otherwise the chunk keeps its columns. A lone button at column 3 leaves columns 1 and 2 empty.
6. Buttons without `row` take the first free cell, scanning rows top to bottom and columns left to right, never beyond `maxColumns`. A button with `col` but no `row` uses the first row where that column is free.
7. Rows with no buttons are not rendered. Empty columns inside a rendered row stay as space. A skipped row number is kept for unplaced buttons (rule 6) to fill first, so a button on row 3 stays on row 3 when rows 1 and 2 have buttons.
8. Equal-spacing sections ignore `row` and `col`. Buttons in priority order fill rows of up to `maxColumns`, each row centered with even gaps.

Changing `maxColumns` or button size in settings updates the grid without a restart.

## Examples

`configs\examples\hello.json` is a single button in the `Examples` section. It is copied next to the exe on build.
