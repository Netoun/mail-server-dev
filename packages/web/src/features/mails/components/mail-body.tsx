import { useRef, useState } from "preact/hooks";

import {
  frameScroller,
  mailFrame,
  mailText,
  viewButton,
  viewSwitch,
  widthSelect,
} from "./mail-body.css";

export type MailSource = { id: number; text: string; size: number };

type MailBodyProps = {
  html: string;
  text: string;
  source?: MailSource;
};

type View = "html" | "text" | "source";

const WIDTHS = ["100%", "1440", "1024", "768", "425", "375", "320"];

// Media queries on device-width ignore the iframe size, so they are rewritten to width.
export const rewriteDeviceWidth = (html: string) =>
  html.replace(/\(\s*((?:min-|max-)?)device-width/g, "($1width");

const formatSize = (bytes: number) =>
  bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`;

// Mail HTML is untrusted, so it renders in a sandboxed iframe: no script runs and links open in
// a new tab. allow-same-origin without allow-scripts only lets the inbox read the content height.
export const MailBody = ({ html, text, source }: MailBodyProps) => {
  const frame = useRef<HTMLIFrameElement>(null);
  const [chosen, setChosen] = useState<View>("html");
  const [width, setWidth] = useState("100%");

  // The chosen view falls back to the part the mail has: HTML first, then text.
  const view: View =
    chosen === "source" && source
      ? "source"
      : chosen === "html" && html
        ? "html"
        : chosen === "text" && text
          ? "text"
          : html
            ? "html"
            : "text";

  const fitContent = () => {
    const element = frame.current;
    const height = element?.contentDocument?.documentElement.scrollHeight;
    if (element && height) element.style.height = `${height}px`;
  };

  return (
    <>
      <div class={viewSwitch} role="group" aria-label="Mail view">
        <button
          type="button"
          class={viewButton}
          aria-pressed={view === "html"}
          disabled={!html}
          onClick={() => setChosen("html")}
        >
          HTML
        </button>
        <button
          type="button"
          class={viewButton}
          aria-pressed={view === "text"}
          disabled={!text}
          onClick={() => setChosen("text")}
        >
          Text
        </button>
        {source && (
          <button
            type="button"
            class={viewButton}
            aria-pressed={view === "source"}
            onClick={() => setChosen("source")}
          >
            Source ({formatSize(source.size)})
          </button>
        )}
        {source && view === "source" && (
          <a class={viewButton} href={`/api/mails/${source.id}/download`} download>
            Download
          </a>
        )}
        {view === "html" && (
          <select
            class={widthSelect}
            aria-label="Preview width"
            value={width}
            onChange={(event) => setWidth(event.currentTarget.value)}
          >
            {WIDTHS.map((value) => (
              <option key={value} value={value}>
                {value === "100%" ? value : `${value} px`}
              </option>
            ))}
          </select>
        )}
      </div>
      {view === "source" && source ? (
        <pre class={mailText}>{source.text}</pre>
      ) : view === "html" ? (
        <div class={frameScroller}>
          <iframe
            ref={frame}
            class={mailFrame}
            style={{ width: width === "100%" ? "100%" : `${width}px` }}
            title="Mail content"
            sandbox="allow-same-origin allow-popups allow-popups-to-escape-sandbox"
            srcdoc={`<base target="_blank">${rewriteDeviceWidth(html)}`}
            onLoad={fitContent}
          />
        </div>
      ) : (
        <pre class={mailText}>{text}</pre>
      )}
    </>
  );
};
