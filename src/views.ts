export type ViewName = "dashboard" | "settings" | "tabs";

export function isShown(name: ViewName): boolean {
  return document.getElementById(`view-${name}`)?.classList.contains("active") ?? false;
}

export function showView(name: ViewName): void {
  document.querySelectorAll<HTMLElement>(".nav-item").forEach((el) => {
    el.classList.toggle("active", el.dataset.view === name);
  });
  document.querySelectorAll<HTMLElement>(".view").forEach((el) => {
    el.classList.toggle("active", el.id === `view-${name}`);
  });
}
