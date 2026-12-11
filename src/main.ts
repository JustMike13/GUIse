import "./styles.css";
import { listen } from "@tauri-apps/api/event";
import { loadConfigs, type ConfigSet } from "./configs";
import { loadAppSettings, renderDashboard, renderNotices, type AppSettings } from "./dashboard";
import { reloadEditors } from "./editor";
import { renderSettings, applyColors } from "./settings";
import { initTerminalEvents } from "./terminal";
import { activate } from "./tabs";
import type { ViewName } from "./views";

const dashboard = document.getElementById("dashboard")!;
const settingsRoot = document.getElementById("settings")!;

let settings: AppSettings;
let current: ConfigSet;
let settingsError: string | null = null;

function drawDashboard(): void {
  renderDashboard(dashboard, current, settings, () => void loadConfigs().then(showConfigs));
}

function showConfigs(set: ConfigSet): void {
  current = set;
  drawDashboard();
  for (const error of set.errors) console.warn(`${error.path}: ${error.message}`);
  const messages = set.errors.map((error) => `${error.path}: ${error.message}`);
  if (settingsError) messages.unshift(`GUIse settings: ${settingsError}`);
  renderNotices(messages);
  void reloadEditors();
}

// Called by the settings page after a successful save. The layout is computed in Rust, so reload it.
async function onAppChange(next: AppSettings): Promise<void> {
  settings = next;
  settingsError = null;
  showConfigs(await loadConfigs());
}

document.querySelectorAll<HTMLButtonElement>(".nav-item").forEach((btn) => {
  btn.addEventListener("click", () => {
    const view = btn.dataset.view as ViewName;
    if (view === "settings") void renderSettings(settingsRoot, current, settings, onAppChange);
    activate(null, view);
  });
});

async function start(): Promise<void> {
  await initTerminalEvents();
  const loaded = await loadAppSettings();
  settings = loaded.settings;
  settingsError = loaded.error;
  applyColors(settings.colors);
  // Listen before the first load, so a change made during startup is not missed.
  await listen<ConfigSet>("configs-changed", (e) => {
    showConfigs(e.payload);
    void renderSettings(settingsRoot, current, settings, onAppChange);
  });
  showConfigs(await loadConfigs());
}

void start();
