import { invoke } from "@tauri-apps/api/core";
import { folderOf, type ConfigEntry } from "./configs";
import { activate, openPanelTab } from "./tabs";

interface EditorState {
  file: string;
  area: HTMLTextAreaElement;
  status: HTMLElement;
  // Text known to match the file on disk.
  saved: string;
}

const editors = new Map<string, EditorState>();

export async function openEditor(entry: ConfigEntry, name: string): Promise<void> {
  const key = `edit:${entry.file}`;
  if (editors.has(key)) {
    activate(key);
    return;
  }
  let text: string;
  try {
    text = await invoke<string>("read_config", { file: entry.file });
  } catch (error) {
    console.error(`Edit '${name}': ${String(error)}`);
    return;
  }
  if (editors.has(key)) {
    activate(key);
    return;
  }

  const panel = document.createElement("div");
  panel.className = "editor";
  const bar = document.createElement("div");
  bar.className = "editor-bar";
  const save = document.createElement("button");
  save.textContent = "Save";
  const saveAs = document.createElement("button");
  saveAs.textContent = "Save As";
  const status = document.createElement("span");
  status.className = "editor-status muted";
  bar.append(save, saveAs, status);
  const area = document.createElement("textarea");
  area.className = "editor-text";
  area.spellcheck = false;
  area.value = text;
  panel.append(bar, area);

  const state: EditorState = { file: entry.file, area, status, saved: text };
  editors.set(key, state);
  area.addEventListener("input", () => {
    status.textContent = area.value === state.saved ? "" : "Unsaved changes";
  });
  save.addEventListener("click", () => void saveFile(state));
  saveAs.addEventListener("click", () => void saveAsPrompt(state));

  openPanelTab({
    key,
    title: `Edit ${name}`,
    icon: null,
    color: null,
    iconDir: folderOf(entry.file),
    panel,
    onClose: () => editors.delete(key),
  });
}

async function saveFile(state: EditorState): Promise<void> {
  const text = state.area.value;
  try {
    await invoke("save_config", { file: state.file, text });
    state.saved = text;
    setStatus(state, "Saved");
  } catch (error) {
    setStatus(state, String(error));
  }
}

async function saveAsPrompt(state: EditorState): Promise<void> {
  const name = await askFileName();
  if (name !== null) await saveNewFile(state, name);
}

// Resolves to the typed name, or null when the dialog is cancelled.
function askFileName(): Promise<string | null> {
  return new Promise((resolve) => {
    const dialog = document.createElement("dialog");
    dialog.className = "name-dialog";
    const form = document.createElement("form");
    const label = document.createElement("label");
    label.textContent = "New file name (.json is added)";
    const input = document.createElement("input");
    input.type = "text";
    const buttons = document.createElement("div");
    buttons.className = "dialog-buttons";
    const cancel = document.createElement("button");
    cancel.type = "button";
    cancel.textContent = "Cancel";
    const ok = document.createElement("button");
    ok.type = "submit";
    ok.textContent = "Save As";
    buttons.append(cancel, ok);
    form.append(label, input, buttons);
    dialog.append(form);
    document.body.append(dialog);

    let answer: string | null = null;
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      answer = input.value;
      dialog.close();
    });
    cancel.addEventListener("click", () => dialog.close());
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(answer);
    });
    dialog.showModal();
    input.focus();
  });
}

async function saveNewFile(state: EditorState, name: string): Promise<void> {
  const text = state.area.value;
  try {
    const file = await invoke<string>("save_config_as", { dir: folderOf(state.file), name, text });
    state.file = file;
    state.saved = text;
    setStatus(state, `Saved as ${baseName(file)}`);
  } catch (error) {
    setStatus(state, String(error));
  }
}

// Called on every config change. Clean editors take the disk text; edited ones keep their text.
export async function reloadEditors(): Promise<void> {
  for (const state of editors.values()) {
    let disk: string;
    try {
      disk = await invoke<string>("read_config", { file: state.file });
    } catch {
      setStatus(state, "File is missing or unreadable");
      continue;
    }
    if (disk === state.saved) continue;
    if (state.area.value === state.saved) {
      state.area.value = disk;
      state.saved = disk;
      setStatus(state, "Reloaded from disk");
    } else {
      state.saved = disk;
      setStatus(state, "Changed on disk; your unsaved edits are kept");
    }
  }
}

function setStatus(state: EditorState, message: string): void {
  state.status.textContent = message;
}

function baseName(file: string): string {
  return file.split(/[\\/]/).pop() ?? file;
}
