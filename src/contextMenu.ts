export type MenuChoice = { kind: "item"; label: string; onSelect: () => void } | { kind: "separator" };

let openMenu: HTMLElement | null = null;

export function showContextMenu(x: number, y: number, choices: MenuChoice[]): void {
  hideContextMenu();
  if (choices.length === 0) return;

  const menu = document.createElement("div");
  menu.className = "context-menu";
  menu.setAttribute("role", "menu");
  for (const choice of choices) {
    if (choice.kind === "separator") {
      menu.append(document.createElement("hr"));
      continue;
    }
    const item = document.createElement("button");
    item.className = "context-item";
    item.setAttribute("role", "menuitem");
    item.textContent = choice.label;
    item.addEventListener("click", () => {
      hideContextMenu();
      choice.onSelect();
    });
    menu.append(item);
  }
  document.body.append(menu);

  // Keep the menu inside the window.
  const left = Math.min(x, window.innerWidth - menu.offsetWidth);
  const top = Math.min(y, window.innerHeight - menu.offsetHeight);
  menu.style.left = `${Math.max(0, left)}px`;
  menu.style.top = `${Math.max(0, top)}px`;
  openMenu = menu;
}

export function hideContextMenu(): void {
  openMenu?.remove();
  openMenu = null;
}

window.addEventListener(
  "pointerdown",
  (event) => {
    if (openMenu && !openMenu.contains(event.target as Node)) hideContextMenu();
  },
  true,
);
window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") hideContextMenu();
});
window.addEventListener("resize", hideContextMenu);
window.addEventListener("blur", hideContextMenu);
window.addEventListener("scroll", hideContextMenu, true);
