import { useRef, useState } from "preact/hooks";

import { mailFrame, mailText, viewButton, viewSwitch } from "./mail-body.css";

export type MailSource = { id: number; text: string; size: number };

type MailBodyProps = {
  html: string;
  text: string;
  source?: MailSource;
};

type View = "html" | "text" | "source";

const formatSize = (bytes: number) =>
  bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`;

// Mail HTML is untrusted, so it renders in a sandboxed iframe: no script runs and links open in
// a new tab. allow-same-origin without allow-scripts only lets the inbox read the content height.
export const MailBody = ({ html, text, source }: MailBodyProps) => {
  const frame = useRef<HTMLIFrameElement>(null);
  const [chosen, setChosen] = useState<View>("html");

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
      </div>
      {view === "source" && source ? (
        <pre class={mailText}>{source.text}</pre>
      ) : view === "html" ? (
        <iframe
          ref={frame}
          class={mailFrame}
          title="Mail content"
          sandbox="allow-same-origin allow-popups allow-popups-to-escape-sandbox"
          srcdoc={`<base target="_blank">${html}`}
          onLoad={fitContent}
        />
      ) : (
        <pre class={mailText}>{text}</pre>
      )}
    </>
  );
};
