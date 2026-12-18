import { invoke } from "@tauri-apps/api/core";
import {
  folderOf,
  type ConfigSet,
  type SaveScope,
  type SettingsField,
  type SettingsSection,
} from "./configs";
import type { AppSettings } from "./dashboard";

const APP_TAB_NAME = "GUIse settings";
const TRUE_WORDS = new Set(["true", "1", "on", "yes"]);

// UI colors: keys stored in GUIse.settings.json and the CSS variables they set.
const COLORS: { key: string; cssVar: string; label: string }[] = [
  { key: "background", cssVar: "--bg", label: "Background" },
  { key: "foreground", cssVar: "--fg", label: "Text" },
  { key: "sidebar", cssVar: "--sidebar-bg", label: "Sidebar" },
  { key: "tab", cssVar: "--tab-bg", label: "Tab" },
  { key: "tabActive", cssVar: "--tab-active-bg", label: "Active tab" },
  { key: "accent", cssVar: "--accent", label: "Accent" },
  { key: "muted", cssVar: "--muted", label: "Muted text" },
];

type NumberKey = "maxColumns" | "buttonWidth" | "buttonHeight" | "gap";

// What a settings field needs to be shown and saved.
interface FieldDef {
  name: string;
  kind: "text" | "number" | "toggle" | "select";
  options: string[];
  scope: SaveScope | null;
  min?: number;
  placeholder?: string;
  note?: string;
  load: () => Promise<string>;
  // Returns the value to show and keep as saved, when it differs from the typed one.
  apply: (value: string) => Promise<string | void>;
}

interface SectionDef {
  name: string;
  collapsed: boolean;
  fields: FieldDef[];
}

interface TabDef {
  key: string;
  name: string;
  sections: SectionDef[];
}

interface SectionRuntime {
  fields: FieldRuntime[];
  save: HTMLButtonElement | null;
}

interface FieldRuntime {
  def: FieldDef;
  section: SectionRuntime;
  row: HTMLElement;
  control: HTMLInputElement | HTMLSelectElement;
  status: HTMLElement;
  fieldSave: HTMLButtonElement | null;
  read: () => string;
  write: (value: string) => void;
  // Last value applied (or loaded). A field is dirty when a save scope is set and the value differs.
  saved: string;
}

let appSettings: AppSettings | null = null;
let onAppChange: ((next: AppSettings) => void) | null = null;
let activeKey: string | null = null;
let generation = 0;
let runtimes: FieldRuntime[] = [];
let sections: SectionRuntime[] = [];
let globalSave: HTMLButtonElement | null = null;

// Sets the UI colors. Colors that are not set keep the stylesheet defaults.
export function applyColors(colors: Record<string, string>): void {
  const root = document.documentElement;
  for (const color of COLORS) {
    const value = colors[color.key];
    if (value) root.style.setProperty(color.cssVar, value);
    else root.style.removeProperty(color.cssVar);
  }
}

export function hasUnsavedSettings(): boolean {
  return runtimes.some(isDirty);
}

// Builds the settings page. Unsaved edits are kept: nothing is rebuilt while a field is dirty.
export async function renderSettings(
  root: HTMLElement,
  set: ConfigSet,
  app: AppSettings,
  onChange: (next: AppSettings) => void,
): Promise<void> {
  if (hasUnsavedSettings()) return;
  appSettings = app;
  onAppChange = onChange;
  runtimes = [];
  sections = [];
  globalSave = null;
  const id = ++generation;

  const tabs = [...configTabs(set), appTab(app)];
  if (!tabs.some((tab) => tab.key === activeKey)) activeKey = tabs[0]?.key ?? null;

  const nav = el("nav", "settings-nav");
  const panes = el("div", "settings-panes");
  const entries = tabs.map((tab) => {
    const button = textButton(tab.name, "settings-nav-item");
    const pane = el("div", "settings-pane");
    pane.append(...tab.sections.map(buildSection));
    nav.append(button);
    panes.append(pane);
    return { key: tab.key, button, pane };
  });
  const show = (key: string | null): void => {
    activeKey = key;
    for (const entry of entries) {
      entry.pane.hidden = entry.key !== key;
      entry.button.classList.toggle("active", entry.key === key);
    }
  };
  for (const entry of entries) entry.button.addEventListener("click", () => show(entry.key));
  show(activeKey);

  const top = el("div", "settings-bar");
  if (runtimes.some((rt) => rt.def.scope === "global")) {
    globalSave = textButton("Save all changes", "settings-save-all");
    globalSave.addEventListener("click", () => void saveGlobal());
    top.append(globalSave);
  }
  const body = el("div", "settings-body");
  body.append(nav, panes);
  root.replaceChildren(top, body);
  refreshDirty();

  await Promise.all(runtimes.map((rt) => loadField(rt, id)));
}

// Settings tabs from every settings config, in config order. Each runs its commands in its config folder.
function configTabs(set: ConfigSet): TabDef[] {
  const tabs: TabDef[] = [];
  for (const entry of set.configs) {
    const kind = entry.kind;
    if (kind.type !== "settings") continue;
    const folder = folderOf(entry.file);
    kind.tabs.forEach((tab, index) => {
      tabs.push({
        key: `${entry.id}/${index}`,
        name: tab.name,
        sections: tab.sections.map((section) => configSection(section, folder)),
      });
    });
  }
  return tabs;
}

function configSection(section: SettingsSection, folder: string): SectionDef {
  return {
    name: section.name,
    collapsed: section.collapsed,
    fields: section.fields.map((field) => configField(field, folder)),
  };
}

function configField(field: SettingsField, folder: string): FieldDef {
  return {
    name: field.name,
    kind: field.type,
    options: field.options,
    scope: field.save,
    load: async () => {
      const text = await invoke<string>("read_field", { baseDir: folder, command: field.get });
      return field.type === "toggle" ? (TRUE_WORDS.has(text.toLowerCase()) ? "true" : "false") : text;
    },
    apply: (value) => invoke<void>("write_field", { baseDir: folder, command: field.set, value }),
  };
}

// The built-in tab: app behavior and UI colors. Changes apply on change.
function appTab(app: AppSettings): TabDef {
  return {
    key: "guise",
    name: APP_TAB_NAME,
    sections: [
      {
        name: "Layout",
        collapsed: false,
        fields: [
          numberField("Max columns", "maxColumns", 1, app),
          numberField("Button width", "buttonWidth", 1, app),
          numberField("Button height", "buttonHeight", 1, app),
          numberField("Gap", "gap", 0, app),
        ],
      },
      {
        name: "Configs",
        collapsed: false,
        fields: [
          {
            name: "Config folder",
            kind: "text",
            options: [],
            scope: "section",
            note: "Applies after restart.",
            load: () => invoke<string>("resolve_config_folder", { value: app.configFolder }),
            apply: async (value) => {
              await saveApp((draft) => {
                draft.configFolder = value.trim();
              });
              return invoke<string>("resolve_config_folder", { value: value.trim() });
            },
          },
        ],
      },
      {
        name: "Colors",
        collapsed: true,
        fields: COLORS.map((color) => colorField(color.label, color.key, app)),
      },
    ],
  };
}

function numberField(name: string, key: NumberKey, min: number, app: AppSettings): FieldDef {
  return {
    name,
    kind: "number",
    options: [],
    scope: "section",
    min,
    load: async () => String(app[key]),
    apply: (value) =>
      saveApp((draft) => {
        draft[key] = wholeNumber(name, value, min);
      }),
  };
}

function colorField(name: string, key: string, app: AppSettings): FieldDef {
  return {
    name,
    kind: "text",
    options: [],
    scope: "section",
    placeholder: "default",
    note: "Hex, like #1e1e1e. Empty uses the default.",
    load: async () => app.colors[key] ?? "",
    apply: (value) =>
      saveApp((draft) => {
        const next = value.trim();
        if (next) draft.colors[key] = next;
        else delete draft.colors[key];
      }),
  };
}

// Saves the app settings file with one change applied, then tells the page owner.
async function saveApp(change: (draft: AppSettings) => void): Promise<void> {
  if (!appSettings) throw new Error("settings not loaded");
  const next: AppSettings = { ...appSettings, colors: { ...appSettings.colors } };
  change(next);
  await invoke<void>("save_app_settings", { settings: next });
  appSettings = next;
  applyColors(next.colors);
  onAppChange?.(next);
}

function wholeNumber(name: string, value: string, min: number): number {
  const n = Number(value);
  if (value.trim() === "" || !Number.isInteger(n) || n < min) {
    throw new Error(`${name} must be a whole number of ${min} or more`);
  }
  return n;
}

function buildSection(def: SectionDef): HTMLElement {
  const wrap = el("section", "settings-section");
  const head = el("div", "settings-section-head");
  const body = el("div", "settings-fields");
  body.hidden = def.collapsed;

  const runtime: SectionRuntime = { fields: [], save: null };
  sections.push(runtime);

  const label = (collapsed: boolean): string => `${collapsed ? "▸" : "▾"} ${def.name}`;
  const toggle = textButton(label(def.collapsed), "section-toggle");
  toggle.setAttribute("aria-expanded", String(!def.collapsed));
  toggle.addEventListener("click", () => {
    body.hidden = !body.hidden;
    toggle.textContent = label(body.hidden);
    toggle.setAttribute("aria-expanded", String(!body.hidden));
  });
  head.append(toggle);

  if (def.fields.some((field) => field.scope === "section")) {
    const save = textButton("Save section");
    save.addEventListener("click", () => void saveSection(runtime));
    runtime.save = save;
    head.append(save);
  }

  for (const field of def.fields) body.append(buildField(field, runtime).row);
  wrap.append(head, body);
  return wrap;
}

function buildField(def: FieldDef, section: SectionRuntime): FieldRuntime {
  const { control, read, write } = createControl(def);
  const row = el("div", "settings-field");
  const name = el("div", "settings-name");
  name.textContent = def.name;
  if (def.note) {
    const note = el("small", "muted");
    note.textContent = def.note;
    name.append(note);
  }
  const status = el("span", "settings-status muted");

  const rt: FieldRuntime = {
    def,
    section,
    row,
    control,
    status,
    fieldSave: null,
    read,
    write,
    saved: read(),
  };
  row.append(name, control, status);

  if (def.scope === "field") {
    const save = textButton("Save");
    save.addEventListener("click", () => void commit(rt, rt.read()));
    rt.fieldSave = save;
    row.append(save);
  }

  control.addEventListener("input", refreshDirty);
  control.addEventListener("change", () => {
    if (def.scope !== null) {
      refreshDirty();
    } else if (rt.read() !== rt.saved) {
      void commit(rt, rt.read());
    }
  });

  runtimes.push(rt);
  section.fields.push(rt);
  return rt;
}

function createControl(def: FieldDef): Pick<FieldRuntime, "control" | "read" | "write"> {
  if (def.kind === "toggle") {
    const input = el("input");
    input.type = "checkbox";
    return {
      control: input,
      read: () => (input.checked ? "true" : "false"),
      write: (value) => {
        input.checked = value === "true";
      },
    };
  }
  if (def.kind === "select") {
    const select = el("select");
    for (const option of def.options) select.append(new Option(option, option));
    return {
      control: select,
      read: () => select.value,
      write: (value) => {
        if (!def.options.includes(value)) select.append(new Option(value, value));
        select.value = value;
      },
    };
  }
  const input = el("input");
  input.type = def.kind === "number" ? "number" : "text";
  if (def.min !== undefined) input.min = String(def.min);
  if (def.placeholder) input.placeholder = def.placeholder;
  return {
    control: input,
    read: () => input.value,
    write: (value) => {
      input.value = value;
    },
  };
}

async function loadField(rt: FieldRuntime, id: number): Promise<void> {
  try {
    const value = await rt.def.load();
    if (id !== generation) return;
    rt.write(value);
    rt.saved = rt.read();
  } catch (error) {
    if (id !== generation) return;
    rt.status.textContent = messageOf(error);
    rt.control.disabled = true;
  }
  refreshDirty();
}

async function commit(rt: FieldRuntime, value: string): Promise<void> {
  rt.status.textContent = "Saving…";
  try {
    const shown = await rt.def.apply(value);
    const next = typeof shown === "string" ? shown : value;
    rt.write(next);
    rt.saved = next;
    rt.status.textContent = "";
  } catch (error) {
    rt.status.textContent = messageOf(error);
  }
  refreshDirty();
}

async function saveSection(section: SectionRuntime): Promise<void> {
  for (const rt of section.fields) {
    if (rt.def.scope === "section" && isDirty(rt)) await commit(rt, rt.read());
  }
}

async function saveGlobal(): Promise<void> {
  for (const rt of runtimes) {
    if (rt.def.scope === "global" && isDirty(rt)) await commit(rt, rt.read());
  }
}

function isDirty(rt: FieldRuntime): boolean {
  return rt.def.scope !== null && rt.read() !== rt.saved;
}

// Marks changed rows and enables only the save buttons that have something to save.
function refreshDirty(): void {
  for (const rt of runtimes) {
    const dirty = isDirty(rt);
    rt.row.classList.toggle("dirty", dirty);
    if (rt.fieldSave) rt.fieldSave.disabled = !dirty;
  }
  for (const section of sections) {
    if (section.save) {
      section.save.disabled = !section.fields.some((rt) => rt.def.scope === "section" && isDirty(rt));
    }
  }
  if (globalSave) {
    globalSave.disabled = !runtimes.some((rt) => rt.def.scope === "global" && isDirty(rt));
  }
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className?: string): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  return node;
}

function textButton(text: string, className?: string): HTMLButtonElement {
  const button = el("button", className);
  button.type = "button";
  button.textContent = text;
  return button;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
