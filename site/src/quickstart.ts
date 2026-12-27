// The source stays readable on GitHub and without JS. A stand-alone bold label
// starts a choice. A ruler or the next heading ends the group.
export function setupChoices(root: Element) {
  const restore: Array<() => void> = [];
  const groups = [
    { label: "Model", options: ["Muse Ember", "OpenAI", "Claude", "Offline"] },
    { label: "Client", options: ["CLI", "HTTP"] },
  ];
  for (const { label, options } of groups) {
    const choices: { button: HTMLButtonElement; panel: HTMLElement }[] = [];
    const select = (value: string) => {
      for (const { button, panel } of choices) {
        const active = button.textContent === value;
        button.setAttribute("aria-pressed", String(active));
        panel.hidden = !active;
      }
    };
    const labels = [...root.querySelectorAll<HTMLElement>("p > strong:only-child")]
      .filter(el => el.parentElement?.textContent?.trim() === el.textContent);
    for (const first of labels.filter(el => el.textContent === options[0])) {
      const rows: HTMLElement[] = [];
      let row = first.parentElement;
      while (row && !row.matches("hr, h2, h3")) {
        rows.push(row);
        row = row.nextElementSibling as HTMLElement | null;
      }
      const markers = rows.filter(el => el.matches("p") && options.includes(el.textContent?.trim() ?? ""));
      if (!options.every((name, i) => markers[i]?.textContent?.trim() === name)) continue;
      const bar = document.createElement("div");
      bar.className = "guide-choices";
      bar.setAttribute("role", "group");
      bar.setAttribute("aria-label", label);
      markers[0].before(bar);
      const divider = row?.matches("hr") ? row : null;
      if (divider) divider.hidden = true;
      restore.push(() => {
        bar.remove();
        if (divider) divider.hidden = false;
      });
      markers.forEach((marker, i) => {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = options[i];
        button.onclick = () => select(options[i]);
        bar.append(button);
        const panel = document.createElement("div");
        const end = markers[i + 1] ? rows.indexOf(markers[i + 1]) : rows.length;
        panel.append(...rows.slice(rows.indexOf(marker) + 1, end));
        marker.replaceWith(panel);
        choices.push({ button, panel });
        restore.push(() => panel.replaceWith(marker, ...panel.childNodes));
      });
    }
    select(options[0]);
  }
  return () => restore.forEach(reset => reset());
}
