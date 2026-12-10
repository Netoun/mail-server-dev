import { useState } from "preact/hooks";
import type { Theme } from "../../lib/theme-store";
import { useDismiss } from "../../lib/use-dismiss";
import { CheckIcon, MoonIcon, SunIcon, SystemIcon } from "../../lib/icons";
import { btnGhost, iconBtn } from "../../lib/ui.css";
import { themeCheck, themeMenu, themeOption } from "./theme-dropdown.css";

const OPTIONS: { value: Theme; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

export function ThemeDropdown({
  theme,
  setTheme,
  resolvedTheme,
}: {
  theme: Theme;
  setTheme: (theme: Theme) => void;
  resolvedTheme: "light" | "dark";
}) {
  const [open, setOpen] = useState(false);
  const ref = useDismiss<HTMLDivElement>(open, () => setOpen(false));
  const Current = theme === "system" ? SystemIcon : resolvedTheme === "dark" ? MoonIcon : SunIcon;

  return (
    <div ref={ref} style={{ position: "relative" }}>
      <button
        type="button"
        aria-label="Change theme"
        aria-expanded={open}
        aria-haspopup="menu"
        class={`${btnGhost} ${iconBtn}`}
        onClick={() => setOpen((o) => !o)}
      >
        <Current />
      </button>
      {open && (
        <div class={themeMenu} role="menu">
          {OPTIONS.map(({ value, label }) => (
            <button
              key={value}
              type="button"
              role="menuitemradio"
              aria-checked={theme === value}
              class={themeOption}
              onClick={() => {
                setTheme(value);
                setOpen(false);
              }}
            >
              {label}
              {theme === value && <CheckIcon class={themeCheck} />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
