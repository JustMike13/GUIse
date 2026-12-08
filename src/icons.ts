import { invoke } from "@tauri-apps/api/core";

// Hand-drawn 24x24 outline icons, drawn with currentColor.
const BUNDLED: Record<string, string> = {
  terminal: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3M13 15h4"/>',
  play: '<path d="M7 5l12 7-12 7z"/>',
  stop: '<rect x="6" y="6" width="12" height="12"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>',
  edit: '<path d="M4 20h4L19 9l-4-4L4 16z"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18"/>',
  server: '<rect x="4" y="4" width="16" height="6" rx="1"/><rect x="4" y="14" width="16" height="6" rx="1"/><path d="M8 7h.01M8 17h.01"/>',
  code: '<path d="M8 8l-4 4 4 4M16 8l4 4-4 4M14 5l-4 14"/>',
};

const IMAGE_ICON = /\.(png|jpe?g|webp|svg|ico)$/i;

// Returns an element of size px square, or null when there is no icon.
// Image paths load asynchronously, relative to baseDir; other values are bundled names or emoji.
export function renderIcon(icon: string | null, baseDir: string, size: number): HTMLElement | null {
  const value = icon?.trim();
  if (!value) return null;

  const holder = document.createElement("span");
  holder.className = "icon";
  holder.style.width = `${size}px`;
  holder.style.height = `${size}px`;

  if (IMAGE_ICON.test(value)) {
    void loadImage(holder, value, baseDir);
  } else if (Object.prototype.hasOwnProperty.call(BUNDLED, value)) {
    holder.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${BUNDLED[value]}</svg>`;
  } else {
    holder.classList.add("icon-emoji");
    holder.style.fontSize = `${Math.round(size * 0.8)}px`;
    holder.textContent = value;
  }
  return holder;
}

async function loadImage(holder: HTMLElement, icon: string, baseDir: string): Promise<void> {
  try {
    const src = await invoke<string>("read_icon", { baseDir, icon });
    const img = document.createElement("img");
    img.src = src;
    img.alt = "";
    holder.append(img);
  } catch (error) {
    console.warn(`icon '${icon}': ${String(error)}`);
  }
}
