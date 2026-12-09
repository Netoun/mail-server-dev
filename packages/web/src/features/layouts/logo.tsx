import "@fontsource-variable/geist-mono";
import { logoAccent, logoStyles, logoWord } from "./logo.css";

// Same drawing as public/favicon.svg; the tile follows the theme through --brand-tile.
export function Logo() {
  return (
    <div class={logoStyles}>
      <svg width="24" height="24" viewBox="0 0 32 32" aria-hidden="true">
        <rect width="32" height="32" rx="8" fill="var(--brand-tile)" />
        <g fill="none" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
          <path d="M11.5 23 5.5 16l6-7M20.5 9l6 7-6 7" stroke="#fff" />
          <path d="m11.5 9 4.5 4.5L20.5 9" stroke="#a48bff" />
        </g>
      </svg>
      <span class={logoWord}>
        mail-server<span class={logoAccent}>-dev</span>
      </span>
    </div>
  );
}
