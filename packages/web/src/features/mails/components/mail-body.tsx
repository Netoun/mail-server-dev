import { useRef } from "preact/hooks";

import { mailFrame, mailText } from "./mail-body.css";

type MailBodyProps = {
  html: string;
  text: string;
};

// Mail HTML is untrusted, so it renders in a sandboxed iframe: no script runs and links open in
// a new tab. allow-same-origin without allow-scripts only lets the inbox read the content height.
export const MailBody = ({ html, text }: MailBodyProps) => {
  const frame = useRef<HTMLIFrameElement>(null);

  if (!html) return <pre class={mailText}>{text}</pre>;

  const fitContent = () => {
    const element = frame.current;
    const height = element?.contentDocument?.documentElement.scrollHeight;
    if (element && height) element.style.height = `${height}px`;
  };

  return (
    <iframe
      ref={frame}
      class={mailFrame}
      title="Mail content"
      sandbox="allow-same-origin allow-popups allow-popups-to-escape-sandbox"
      srcdoc={`<base target="_blank">${html}`}
      onLoad={fitContent}
    />
  );
};
