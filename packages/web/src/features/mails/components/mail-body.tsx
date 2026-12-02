import { useRef, useState } from "preact/hooks";

import { mailFrame, mailText, viewButton, viewSwitch } from "./mail-body.css";

type MailBodyProps = {
  html: string;
  text: string;
};

type View = "html" | "text";

// Mail HTML is untrusted, so it renders in a sandboxed iframe: no script runs and links open in
// a new tab. allow-same-origin without allow-scripts only lets the inbox read the content height.
export const MailBody = ({ html, text }: MailBodyProps) => {
  const frame = useRef<HTMLIFrameElement>(null);
  const [chosen, setChosen] = useState<View>("html");

  // The chosen view falls back to the part the mail has: HTML first, then text.
  const view: View =
    chosen === "html" && html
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
      </div>
      {view === "html" ? (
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
