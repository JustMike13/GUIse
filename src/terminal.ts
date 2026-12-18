import "@xterm/xterm/css/xterm.css";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Run } from "./configs";

interface OutputEvent {
  id: string;
  data: string;
}

interface ExitEvent {
  id: string;
  code: number | null;
}

const panes = new Map<string, TerminalPane>();
let nextId = 0;

// Must run before any terminal is opened so no output is missed.
export async function initTerminalEvents(): Promise<void> {
  await listen<OutputEvent>("terminal-output", (e) => panes.get(e.payload.id)?.write(e.payload.data));
  await listen<ExitEvent>("terminal-exit", (e) => panes.get(e.payload.id)?.exited(e.payload.code));
}

export class TerminalPane {
  readonly element: HTMLDivElement;
  private readonly id: string;
  private readonly term: Terminal;
  private readonly fit = new FitAddon();
  private readonly observer: ResizeObserver;
  private startup: Promise<void> | null = null;
  private opened = false;
  private finished = false;

  constructor(
    parent: HTMLElement,
    private readonly run: Run,
    private readonly baseDir: string,
  ) {
    this.id = `terminal-${++nextId}`;
    this.element = document.createElement("div");
    this.element.className = "pane";
    parent.append(this.element);

    this.term = new Terminal({
      cursorBlink: true,
      scrollback: 5000,
      fontFamily: "Consolas, 'Cascadia Mono', monospace",
      fontSize: 14,
      // Colors set on the settings page are inline on the root; without them the terminal keeps its dark default.
      theme: {
        background: document.documentElement.style.getPropertyValue("--bg").trim() || "#1e1e1e",
        foreground: document.documentElement.style.getPropertyValue("--fg").trim() || "#e6e6e6",
      },
    });
    this.term.loadAddon(this.fit);
    this.term.open(this.element);

    this.term.attachCustomKeyEventHandler((event) => {
      if (!event.ctrlKey || event.altKey || event.metaKey) return true;
      const key = event.key.toLowerCase();
      if (key === "v") {
        // Returning false lets the browser fire its native paste event, which xterm handles.
        return false;
      }
      if (key === "c" && (event.shiftKey || this.term.hasSelection())) {
        if (event.type === "keydown") {
          event.preventDefault();
          const text = this.term.getSelection();
          if (text) void navigator.clipboard.writeText(text).catch(() => {});
        }
        return false;
      }
      return true;
    });

    this.term.onData((data) => {
      if (this.opened && !this.finished) void invoke("terminal_write", { id: this.id, data }).catch(() => {});
    });
    this.term.onResize(({ cols, rows }) => {
      if (this.opened && !this.finished) void invoke("terminal_resize", { id: this.id, cols, rows }).catch(() => {});
    });

    this.observer = new ResizeObserver(() => this.refit());
    this.observer.observe(this.element);
    panes.set(this.id, this);
  }

  show(): void {
    this.element.classList.add("active");
    this.refit();
    if (!this.startup) this.startup = this.start();
    this.term.focus();
  }

  hide(): void {
    this.element.classList.remove("active");
  }

  write(data: string): void {
    this.term.write(data);
  }

  exited(code: number | null): void {
    this.finished = true;
    this.term.writeln(`\r\n[process exited${code === null ? "" : ` with code ${code}`}]`);
  }

  // Closing the tab applies the run's onClose policy in the backend.
  async dispose(): Promise<void> {
    panes.delete(this.id);
    this.observer.disconnect();
    // A start still in flight must finish first, or its PTY would never be closed.
    if (this.startup) await this.startup;
    if (this.opened) await invoke("terminal_close", { id: this.id }).catch(() => {});
    this.term.dispose();
    this.element.remove();
  }

  private refit(): void {
    if (this.element.classList.contains("active")) this.fit.fit();
  }

  private async start(): Promise<void> {
    this.fit.fit();
    try {
      await invoke("terminal_open", {
        id: this.id,
        run: this.run,
        baseDir: this.baseDir,
        cols: this.term.cols,
        rows: this.term.rows,
      });
      this.opened = true;
      // Resizes made before the PTY existed were dropped, so send the current size once.
      await invoke("terminal_resize", { id: this.id, cols: this.term.cols, rows: this.term.rows }).catch(() => {});
    } catch (error) {
      this.finished = true;
      this.term.writeln(`\r\n[failed to start: ${String(error)}]`);
    }
  }
}
