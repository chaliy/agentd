// Keep the global menu independent of the agentd sidebar and search dialog.
const header = document.querySelector<HTMLElement>(".er-header");
const toggle = header?.querySelector<HTMLButtonElement>(".er-h-menu-toggle");
if (header && toggle) {
  const close = () => {
    if (toggle.getAttribute("aria-expanded") === "true") toggle.click();
  };
  toggle.addEventListener("click", () => {
    const open = toggle.getAttribute("aria-expanded") === "true";
    toggle.setAttribute("aria-label", open ? "Close Everruns menu" : "Open Everruns menu");
  });
  document.addEventListener("pointerdown", (event) => {
    if (!header.contains(event.target as Node)) close();
  });
  header.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      close();
      if (toggle.offsetWidth) toggle.focus();
      else header.querySelector<HTMLElement>(".er-h-logo-link")?.focus();
    }
  });
  matchMedia("(min-width: 769px)").addEventListener("change", close);
}
