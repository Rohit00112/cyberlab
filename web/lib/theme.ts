/** Light, dark, or the choice of the device. Saved in this browser only. */
export type Theme = "light" | "dark" | "system";
const KEY = "cyberlab-theme";

/** Runs before the first paint, so the page does not flash in the wrong theme. */
export const THEME_SCRIPT = `try{var t=localStorage.getItem("${KEY}")}catch(e){}
if(t==="dark"||(t!=="light"&&matchMedia("(prefers-color-scheme: dark)").matches))document.documentElement.classList.add("dark")`;

export function readTheme(): Theme {
  try {
    const saved = localStorage.getItem(KEY);
    return saved === "light" || saved === "dark" ? saved : "system";
  } catch {
    return "system";
  }
}

export function applyTheme(theme: Theme) {
  const dark = theme === "dark" || (theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
  try {
    if (theme === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, theme);
  } catch {
    // Storage can be blocked. The choice then lasts until the page closes.
  }
}
