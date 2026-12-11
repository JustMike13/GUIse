import { invoke } from "@tauri-apps/api/core";
import { findConfig, folderOf, type ConfigSet, type Run, type TabEntry } from "./configs";
import { renderIcon } from "./icons";
import { TerminalPane } from "./terminal";
import { showView, type ViewName } from "./views";

interface SubtabSpec {
  label: string;
  run: Run;
  baseDir: string;
}

interface Subtab {
  pane: TerminalPane;
  button: HTMLButtonElement;
}

interface OpenTab {
  key: string;
  title: string;
  tabEl: HTMLElement;
  body: HTMLElement;
  strip: HTMLElement;
  panes: HTMLElement;
  subtabs: Subtab[];
  active: number;
  onClose: (() => void) | null;
}

interface TabSource {
  key: string;
  title: string;
  icon: string | null;
  color: string | null;
  iconDir: string;
  specs: SubtabSpec[];
  panel?: HTMLElement;
  onClose?: () => void;
}

export interface PanelSource {
  key: string;
  title: string;
  icon: string | null;
  color: string | null;
  iconDir: string;
  panel: HTMLElement;
  onClose: () => void;
}

const tabbar = document.getElementById("tabbar")!;
const tabHost = document.getElementById("tab-host")!;
const homeTab = tabbar.querySelector<HTMLElement>('[data-tab="home"]')!;
const openTabs = new Map<string, OpenTab>();
let activeKey: string | null = null;
let runCount = 0;

homeTab.addEventListener("click", () => activate(null, "dashboard"));

export function openTab(entry: TabEntry, set: ConfigSet): void {
  if (openTabs.has(entry.id)) {
    activate(entry.id);
    return;
  }
  const specs = subtabSpecs(entry, set);
  if (!specs) return;
  openNewTab({
    key: entry.id,
    title: entry.kind.name,
    icon: entry.kind.icon,
    color: entry.kind.color,
    iconDir: folderOf(entry.file),
    specs,
  });
}

// A tab that shows one custom panel instead of terminals.
export function openPanelTab(source: PanelSource): void {
  if (openTabs.has(source.key)) {
    activate(source.key);
    return;
  }
  openNewTab({ ...source, specs: [] });
}

export interface RunRequest {
  run: Run;
  title: string;
  icon: string | null;
  color: string | null;
  baseDir: string;
}

// Background runs start with no terminal. Other runs open in a new tab, or as a subtab of the tab named by `target`.
export function openRun({ run, title, icon, color, baseDir }: RunRequest): void {
  if (run.background) {
    void invoke("run_background", { run, baseDir }).catch((error) => console.warn(`${title}: ${String(error)}`));
    return;
  }
  const spec: SubtabSpec = { label: run.name ?? title, run, baseDir };
  const target = run.target?.trim();
  if (target && target !== "new") {
    // Ad-hoc run tabs are titled by their run name, so they are never reused as a target.
    const existing = Array.from(openTabs.values()).find(
      (tab) => tab.title === target && tab.subtabs.length > 0 && !tab.key.startsWith("run:"),
    );
    if (existing) {
      showSubtab(existing, addSubtab(existing, spec));
      activate(existing.key);
      return;
    }
    openNewTab({ key: `target:${target}`, title: target, icon, color, iconDir: baseDir, specs: [spec] });
    return;
  }
  runCount += 1;
  openNewTab({ key: `run:${runCount}`, title: spec.label, icon, color, iconDir: baseDir, specs: [spec] });
}

function openNewTab(source: TabSource): void {
  const { key, title, icon, color, iconDir, specs, panel, onClose } = source;
  const tabEl = document.createElement("div");
  tabEl.className = "tab";
  tabEl.setAttribute("role", "tab");
  if (color) tabEl.style.setProperty("--tab-color", color);
  const iconEl = renderIcon(icon, iconDir, 16);
  if (iconEl) tabEl.append(iconEl);
  const titleEl = document.createElement("span");
  titleEl.textContent = title;
  const close = document.createElement("button");
  close.className = "tab-close";
  close.textContent = "×";
  close.setAttribute("aria-label", `Close ${title}`);
  tabEl.append(titleEl, close);
  tabbar.append(tabEl);

  const body = document.createElement("div");
  body.className = "tab-body";
  const strip = document.createElement("div");
  strip.className = "subtabs single";
  const panes = document.createElement("div");
  panes.className = "panes";
  body.append(strip, panes);
  if (panel) panes.append(panel);
  tabHost.append(body);

  const tab: OpenTab = { key, title, tabEl, body, strip, panes, subtabs: [], active: 0, onClose: onClose ?? null };
  for (const spec of specs) addSubtab(tab, spec);
  openTabs.set(key, tab);

  tabEl.addEventListener("click", (event) => {
    if (event.target === close) return;
    activate(key);
  });
  close.addEventListener("click", () => void closeTab(key));
  activate(key);
}

// The subtab strip shows only when a tab has more than one subtab.
function addSubtab(tab: OpenTab, spec: SubtabSpec): number {
  const pane = new TerminalPane(tab.panes, spec.run, spec.baseDir);
  const button = document.createElement("button");
  button.className = "subtab";
  button.textContent = spec.label;
  const index = tab.subtabs.length;
  button.addEventListener("click", () => showSubtab(tab, index));
  tab.strip.append(button);
  tab.subtabs.push({ pane, button });
  tab.strip.classList.toggle("single", tab.subtabs.length < 2);
  return index;
}

export function activate(key: string | null, view: ViewName = "dashboard"): void {
  activeKey = key;
  homeTab.classList.toggle("active", key === null && view === "dashboard");
  for (const [id, tab] of openTabs) {
    const on = id === key;
    tab.tabEl.classList.toggle("active", on);
    tab.body.classList.toggle("active", on);
  }
  if (key === null) {
    showView(view);
    return;
  }
  showView("tabs");
  const tab = openTabs.get(key);
  if (tab && tab.subtabs.length > 0) showSubtab(tab, tab.active);
}

async function closeTab(key: string): Promise<void> {
  const tab = openTabs.get(key);
  if (!tab) return;
  openTabs.delete(key);
  tab.tabEl.remove();
  tab.body.remove();
  tab.onClose?.();
  if (activeKey === key) {
    const last = Array.from(openTabs.keys()).pop();
    activate(last ?? null, "dashboard");
  }
  await Promise.all(tab.subtabs.map((subtab) => subtab.pane.dispose()));
}

function showSubtab(tab: OpenTab, index: number): void {
  tab.active = index;
  tab.subtabs.forEach((subtab, i) => {
    subtab.button.classList.toggle("active", i === index);
    if (i !== index) subtab.pane.hide();
  });
  tab.subtabs[index].pane.show();
}

// A subtab ref must point to a button with a single run (validated in Rust). Inline nodes use the tab's folder.
function subtabSpecs(entry: TabEntry, set: ConfigSet): SubtabSpec[] | null {
  const { content, name } = entry.kind;
  const folder = folderOf(entry.file);
  if ("terminal" in content) {
    return [{ label: name, run: content.terminal, baseDir: folder }];
  }
  const specs: SubtabSpec[] = [];
  for (const node of content.subtabs) {
    if ("ref" in node) {
      const target = findConfig(set, node.ref);
      if (!target || target.kind.type !== "button" || !("run" in target.kind.action)) {
        console.error(`Tab '${name}': subtab ref '${node.ref}' does not resolve to a single run`);
        return null;
      }
      specs.push({
        label: target.kind.name,
        run: target.kind.action.run,
        baseDir: folderOf(target.file),
      });
    } else {
      specs.push({ label: node.name ?? node.command, run: node, baseDir: folder });
    }
  }
  return specs;
}
