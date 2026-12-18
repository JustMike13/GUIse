import { invoke } from "@tauri-apps/api/core";

export interface Run {
  command: string;
  name: string | null;
  cwd: string | null;
  env: Record<string, string>;
  target: string | null;
  onClose: "kill" | "keep";
  background: boolean;
}

export type SubtabNode = { ref: string } | Run;

export interface MenuDefault {
  enabled: boolean;
  label: string | null;
}

export interface MenuItem {
  name: string;
  action: string;
  target: string | null;
}

export interface ContextMenu {
  edit: MenuDefault;
  refresh: MenuDefault;
  items: MenuItem[];
}

export interface TabConfig {
  type: "tab";
  name: string;
  icon: string | null;
  color: string | null;
  contextMenu: ContextMenu;
  content: { terminal: Run } | { subtabs: SubtabNode[] };
}

export interface Condition {
  command: string;
  exitCode: number | null;
  stdoutEquals: string | null;
  stdoutContains: string | null;
}

export interface ButtonOption {
  name: string | null;
  icon: string | null;
  color: string | null;
  when: Condition | null;
  run: Run;
}

export interface ButtonConfig {
  type: "button";
  name: string;
  icon: string | null;
  color: string | null;
  contextMenu: ContextMenu;
  action: { run: Run } | { options: ButtonOption[] };
}

export type SaveScope = "field" | "section" | "global";

export interface SettingsField {
  name: string;
  get: string;
  set: string;
  save: SaveScope | null;
  type: "text" | "number" | "toggle" | "select";
  options: string[];
}

export interface SettingsSection {
  name: string;
  collapsed: boolean;
  fields: SettingsField[];
}

export interface SettingsTab {
  name: string;
  sections: SettingsSection[];
}

export interface SettingsConfig {
  type: "settings";
  tabs: SettingsTab[];
}

export interface ConfigEntry {
  id: string;
  path: string;
  file: string;
  kind: TabConfig | ButtonConfig | SettingsConfig;
}

export interface TabEntry extends ConfigEntry {
  kind: TabConfig;
}

export interface DashItem {
  id: string;
  row: number;
  col: number;
}

export interface DashSection {
  name: string | null;
  equalSpacing: boolean;
  items: DashItem[];
}

export interface ConfigSet {
  root: string;
  sections: unknown[];
  configs: ConfigEntry[];
  errors: { path: string; message: string }[];
  dashboard: DashSection[];
}

export function loadConfigs(): Promise<ConfigSet> {
  return invoke<ConfigSet>("load_configs");
}

export function tabEntries(set: ConfigSet): TabEntry[] {
  return set.configs.filter((c): c is TabEntry => c.kind.type === "tab");
}

// Matches an id or relative path as written, then without ".json" (same rule as the Rust side).
export function findConfig(set: ConfigSet, reference: string): ConfigEntry | undefined {
  const normalized = reference.trim().replace(/\\/g, "/").replace(/^(\.\/)+/, "");
  const find = (key: string) => set.configs.find((c) => c.id === key || c.path === key);
  return find(normalized) ?? find(normalized.replace(/\.json$/, ""));
}

export function folderOf(file: string): string {
  return file.replace(/[\\/][^\\/]*$/, "");
}
