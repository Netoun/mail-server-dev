import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";

import type { MailCheck, MailHeader } from "../../../types/mail.type";
import { MailChecks } from "./mail-checks";
import { MailHeaders } from "./mail-headers";

import {
  frameScroller,
  frameStage,
  mailFrame,
  mailSource,
  mailText,
  panel,
  toolbar,
  toolbarSpacer,
  widthSelect,
} from "./mail-body.css";
import { DownloadIcon } from "../../../lib/icons";
import { usePreviewStore } from "../../../lib/preview-store";
import { btnOutline, segment, segmentCount, segmented } from "../../../lib/ui.css";

export type MailSource = { id: number; text: string; size: number };

type MailBodyProps = {
  mailId: number;
  html: string;
  text: string;
  /** Undefined while the source is loading. */
  source?: MailSource;
  /** Undefined while the headers are loading. */
  headers?: MailHeader[];
  /** Undefined while the checks are loading. */
  checks?: MailCheck[];
};

type View = "html" | "text" | "source" | "headers" | "checks";

const WIDTHS = ["100%", "1440", "1024", "768", "425", "375", "320"];

// Media queries on device-width ignore the iframe size, so they are rewritten to width.
export const rewriteDeviceWidth = (html: string) =>
  html.replace(/\(\s*((?:min-|max-)?)device-width/g, "($1width");

// The preview frame is always a light scheme, so the mail's dark rules never apply. In dark mode
// they are forced on (an always-true min-width) and its light rules off (an always-false one).
export const rewriteColorScheme = (html: string, dark: boolean) =>
  dark
    ? html
        .replace(/\(\s*prefers-color-scheme\s*:\s*dark\s*\)/gi, "(min-width: 0px)")
        .replace(/\(\s*prefers-color-scheme\s*:\s*light\s*\)/gi, "(max-width: 0px)")
    : html;

// An image that is slow or never answers holds back the load event: past this delay (ms), the
// mail shows as it is.
const LOAD_LIMIT = 300;

type MailFrameProps = { srcdoc: string; width: string; loading: boolean; onReady: () => void };

// Mail HTML is untrusted, so it renders in a sandboxed iframe: no script runs and links open in
// a new tab. allow-same-origin without allow-scripts only lets the inbox read the content height.
const MailFrame = ({ srcdoc, width, loading, onReady }: MailFrameProps) => {
  const frame = useRef<HTMLIFrameElement>(null);
  // The frame grows to its content so the page scrolls, not a box inside it. Its document is
  // read from here (allow-same-origin): the mail itself never runs a script.
  const [doc, setDoc] = useState<HTMLElement | null>(null);
  const ready = () => {
    setDoc(frame.current?.contentDocument?.documentElement ?? null);
    onReady();
  };

  useEffect(() => {
    const timer = setTimeout(ready, LOAD_LIMIT);
    return () => clearTimeout(timer);
  }, []);

  // A layout effect, so the frame has its height in the same paint that shows it.
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element || !doc) return;
    // Collapsing first lets the frame shrink too: scrollHeight never reports less than the viewport.
    const fit = () => {
      element.style.height = "0px";
      element.style.height = `${doc.scrollHeight}px`;
    };
    fit();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(fit);
    observer.observe(doc);
    return () => observer.disconnect();
  }, [doc, width]);

  return (
    <iframe
      ref={frame}
      class={mailFrame}
      data-loading={loading}
      style={{ width: width === "100%" ? "100%" : `${width}px` }}
      title="Mail content"
      sandbox="allow-same-origin allow-popups allow-popups-to-escape-sandbox"
      srcdoc={srcdoc}
      onLoad={ready}
    />
  );
};

// A frame paints an empty white page while its document loads. The next mail therefore loads in a
// second, hidden frame, and the previous one stays on screen until it is ready.
const MailPreview = ({ srcdoc, width }: { srcdoc: string; width: string }) => {
  const [shown, setShown] = useState<string | null>(null);
  const frames = shown === null || shown === srcdoc ? [srcdoc] : [shown, srcdoc];

  return (
    <section class={frameStage} aria-label="Rendered mail, sandboxed">
      <div class={frameScroller}>
        {frames.map((content) => (
          <MailFrame
            key={content}
            srcdoc={content}
            width={width}
            loading={content !== shown}
            onReady={() => setShown(content)}
          />
        ))}
      </div>
    </section>
  );
};

export const MailBody = ({ mailId, html, text, source, headers, checks }: MailBodyProps) => {
  const [chosen, setChosen] = useState<View>("html");
  const width = usePreviewStore((state) => state.width);
  const setWidth = usePreviewStore((state) => state.setWidth);
  const dark = usePreviewStore((state) => state.dark);
  const toggleDark = usePreviewStore((state) => state.toggleDark);

  // The chosen view falls back to the part the mail has: HTML first, then text. It is kept from
  // one mail to the next, like the preview width.
  const view: View =
    chosen === "headers" || chosen === "source" || chosen === "checks"
      ? chosen
      : chosen === "html" && html
        ? "html"
        : chosen === "text" && text
          ? "text"
          : html
            ? "html"
            : "text";

  return (
    <>
      <div class={toolbar}>
        <div class={segmented} role="group" aria-label="Mail view">
          <button
            type="button"
            class={segment}
            aria-pressed={view === "html"}
            disabled={!html}
            onClick={() => setChosen("html")}
          >
            HTML
          </button>
          <button
            type="button"
            class={segment}
            aria-pressed={view === "text"}
            disabled={!text}
            onClick={() => setChosen("text")}
          >
            Text
          </button>
          <button
            type="button"
            class={segment}
            aria-pressed={view === "source"}
            onClick={() => setChosen("source")}
          >
            Source
          </button>
          <button
            type="button"
            class={segment}
            aria-pressed={view === "headers"}
            onClick={() => setChosen("headers")}
          >
            Headers
          </button>
          <button
            type="button"
            class={segment}
            aria-pressed={view === "checks"}
            onClick={() => setChosen("checks")}
          >
            Checks{" "}
            {checks && checks.length > 0 && <small class={segmentCount}>{checks.length}</small>}
          </button>
        </div>
        <span class={toolbarSpacer} />
        {view === "html" && (
          <button type="button" class={btnOutline} aria-pressed={dark} onClick={toggleDark}>
            prefers-color-scheme: dark
          </button>
        )}
        {view === "html" && (
          <select
            class={`${btnOutline} ${widthSelect}`}
            aria-label="Preview width"
            value={width}
            onChange={(event) => setWidth(event.currentTarget.value)}
          >
            {WIDTHS.map((value) => (
              <option key={value} value={value}>
                {value === "100%" ? "Full width" : `${value} px`}
              </option>
            ))}
          </select>
        )}
        <a class={btnOutline} href={`api/mails/${mailId}/download`} download>
          <DownloadIcon />
          Download .eml
        </a>
      </div>
      {view === "checks" ? (
        <div class={panel}>{checks ? <MailChecks checks={checks} /> : <p>Loading…</p>}</div>
      ) : view === "headers" ? (
        <div class={panel}>{headers ? <MailHeaders headers={headers} /> : <p>Loading…</p>}</div>
      ) : view === "source" ? (
        source ? (
          <pre class={`${panel} ${mailText} ${mailSource}`}>{source.text}</pre>
        ) : (
          <div class={panel}>
            <p>Loading…</p>
          </div>
        )
      ) : view === "html" ? (
        <MailPreview
          srcdoc={`<base target="_blank">${rewriteColorScheme(rewriteDeviceWidth(html), dark)}`}
          width={width}
        />
      ) : (
        <pre class={`${panel} ${mailText}`}>{text}</pre>
      )}
    </>
  );
};
