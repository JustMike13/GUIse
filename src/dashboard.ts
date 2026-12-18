import { invoke } from "@tauri-apps/api/core";
import {
  folderOf,
  type ButtonConfig,
  type ButtonOption,
  type ConfigEntry,
  type ConfigSet,
  type DashItem,
  type DashSection,
  type Run,
  type TabConfig,
  type TabEntry,
} from "./configs";
import { showContextMenu, type MenuChoice } from "./contextMenu";
import { openEditor } from "./editor";
import { renderIcon } from "./icons";
import { openRun, openTab } from "./tabs";

export interface AppSettings {
  maxColumns: number;
  buttonWidth: number;
  buttonHeight: number;
  gap: number;
  configFolder: string;
  colors: Record<string, string>;
}

interface LoadedSettings {
  settings: AppSettings;
  error: string | null;
}

interface Context {
  set: ConfigSet;
  entries: Map<string, ConfigEntry>;
  iconSize: number;
  refresh: () => void;
}

export interface StartupSettings {
  settings: AppSettings;
  error: string | null;
}

export async function loadAppSettings(): Promise<StartupSettings> {
  const loaded = await invoke<LoadedSettings>("get_settings");
  // Rust omits "colors" when it is empty.
  const settings = { ...loaded.settings, colors: loaded.settings.colors ?? {} };
  return { settings, error: loaded.error };
}

export interface Notice {
  message: string;
  // Config file the Edit link opens, or null when the notice is not about a file.
  file: string | null;
}

// No notices hides the notice box.
export function renderNotices(notices: Notice[]): void {
  const box = document.getElementById("notices")!;
  box.replaceChildren(
    ...notices.map((notice) => {
      const line = document.createElement("div");
      line.className = "notice";
      const text = document.createElement("span");
      text.textContent = notice.message;
      line.append(text);
      if (notice.file) {
        const file = notice.file;
        const edit = document.createElement("button");
        edit.type = "button";
        edit.textContent = "Edit";
        edit.addEventListener("click", () => void openEditor(file, file.split(/[\\/]/).pop() ?? file));
        line.append(edit);
      }
      return line;
    }),
  );
  box.hidden = notices.length === 0;
}

export function renderDashboard(
  root: HTMLElement,
  set: ConfigSet,
  settings: AppSettings,
  refresh: () => void,
): void {
  root.style.setProperty("--max-columns", String(settings.maxColumns));
  root.style.setProperty("--button-width", `${settings.buttonWidth}px`);
  root.style.setProperty("--button-height", `${settings.buttonHeight}px`);
  root.style.setProperty("--gap", `${settings.gap}px`);

  const entries = new Map<string, ConfigEntry>();
  for (const config of set.configs) entries.set(config.id, config);
  const ctx: Context = {
    set,
    entries,
    iconSize: Math.round(Math.min(settings.buttonWidth, settings.buttonHeight) * 0.35),
    refresh,
  };
  root.replaceChildren(...set.dashboard.map((section) => renderSection(section, ctx)));
}

function renderSection(section: DashSection, ctx: Context): HTMLElement {
  const wrap = document.createElement("section");
  wrap.className = "dash-section";
  const heading = document.createElement("h2");
  heading.textContent = section.name ?? "Others";

  const body = document.createElement("div");
  if (section.equalSpacing) {
    body.className = "dash-rows";
    for (const row of groupRows(section.items)) {
      const line = document.createElement("div");
      line.className = "dash-row";
      for (const item of row) {
        const tile = tileOf(item, ctx);
        if (tile) line.append(tile);
      }
      body.append(line);
    }
  } else {
    body.className = "dash-grid";
    for (const item of section.items) {
      const tile = tileOf(item, ctx);
      if (!tile) continue;
      tile.style.gridRow = String(item.row);
      tile.style.gridColumn = String(item.col);
      body.append(tile);
    }
  }
  wrap.append(heading, body);
  return wrap;
}

// Equal-spacing items arrive in row order; keep that order within each row.
function groupRows(items: DashItem[]): DashItem[][] {
  const rows = new Map<number, DashItem[]>();
  for (const item of items) {
    const row = rows.get(item.row) ?? [];
    row.push(item);
    rows.set(item.row, row);
  }
  return Array.from(rows.values());
}

function tileOf(item: DashItem, ctx: Context): HTMLButtonElement | null {
  const entry = ctx.entries.get(item.id);
  if (!entry) return null;
  const kind = entry.kind;
  if (kind.type !== "tab" && kind.type !== "button") return null;
  const baseDir = folderOf(entry.file);
  const tile = document.createElement("button");
  tile.className = "tile";
  tile.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    showContextMenu(event.clientX, event.clientY, menuChoices(entry, kind, ctx));
  });

  if (kind.type === "tab") {
    fillTile(tile, kind.name, kind.icon, kind.color, baseDir, ctx.iconSize);
    tile.addEventListener("click", () => openTab(entry as TabEntry, ctx.set));
    return tile;
  }

  if ("run" in kind.action) {
    const { run } = kind.action;
    fillTile(tile, kind.name, kind.icon, kind.color, baseDir, ctx.iconSize);
    tile.addEventListener("click", () =>
      openRun({ run, title: kind.name, icon: kind.icon, color: kind.color, baseDir }),
    );
    return tile;
  }

  fillTile(tile, kind.name, kind.icon, kind.color, baseDir, ctx.iconSize);
  tile.classList.add("pending");
  void chooseOption(tile, kind, kind.action.options, baseDir, ctx);
  return tile;
}

// Right-click choices for a tile. Custom items open like the tile itself.
function menuChoices(entry: ConfigEntry, kind: TabConfig | ButtonConfig, ctx: Context): MenuChoice[] {
  const menu = kind.contextMenu;
  const baseDir = folderOf(entry.file);
  const choices: MenuChoice[] = [];
  if (menu.edit.enabled) {
    choices.push({
      kind: "item",
      label: menu.edit.label ?? "Edit",
      onSelect: () => void openEditor(entry.file, kind.name),
    });
  }
  if (menu.refresh.enabled) {
    choices.push({ kind: "item", label: menu.refresh.label ?? "Refresh", onSelect: ctx.refresh });
  }
  if (choices.length > 0 && menu.items.length > 0) choices.push({ kind: "separator" });
  for (const item of menu.items) {
    const run: Run = {
      command: item.action,
      name: item.name,
      cwd: null,
      env: {},
      target: item.target,
      onClose: "kill",
      background: false,
    };
    choices.push({
      kind: "item",
      label: item.name,
      onSelect: () => openRun({ run, title: item.name, icon: kind.icon, color: kind.color, baseDir }),
    });
  }
  return choices;
}

// The tile does nothing until the backend has checked the conditions.
async function chooseOption(
  tile: HTMLButtonElement,
  button: ButtonConfig,
  options: ButtonOption[],
  baseDir: string,
  ctx: Context,
): Promise<void> {
  let index = options.length - 1;
  try {
    index = await invoke<number>("choose_option", {
      baseDir,
      conditions: options.map((option) => option.when),
    });
  } catch (error) {
    console.warn(`button '${button.name}': ${String(error)}`);
  }
  const option = options[index];
  const title = option.name ?? button.name;
  const icon = option.icon ?? button.icon;
  const color = option.color ?? button.color;
  fillTile(tile, title, icon, color, baseDir, ctx.iconSize);
  tile.classList.remove("pending");
  const { run } = option;
  tile.addEventListener("click", () => openRun({ run, title, icon, color, baseDir }));
}

function fillTile(
  tile: HTMLElement,
  label: string,
  icon: string | null,
  color: string | null,
  baseDir: string,
  iconSize: number,
): void {
  tile.replaceChildren();
  if (color) tile.style.setProperty("--tile-color", color);
  else tile.style.removeProperty("--tile-color");
  const iconEl = renderIcon(icon, baseDir, iconSize);
  if (iconEl) tile.append(iconEl);
  const text = document.createElement("span");
  text.className = "tile-name";
  text.textContent = label;
  tile.append(text);
}
