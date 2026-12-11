import { useQuery } from "@tanstack/react-query";
import { useState } from "preact/hooks";
import { CopyIcon } from "../../../lib/icons";
import { stage } from "../../../lib/ui.css";
import {
  homeCode,
  homeComment,
  homeCopy,
  homeFacts,
  homeIntro,
  homeKey,
  homeLead,
  homePage,
  homeSnippet,
  homeSnippetHead,
  homeSnippets,
  homeStage,
  homeTitle,
  homeValue,
} from "./home-page.css";
import { apiFetch } from "../../../lib/api";

export type ServerConfig = {
  version: string;
  smtpPort: string;
  apiPort: string;
  options: { staticDir: string; relay: boolean; faultRules?: string | null };
};

const COMPOSE = `mail:
  image: netoun/mail-server-dev
  ports:
    - "1080:1080"  # inbox
    - "1025:1025"  # smtp`;

const env = (port: string) => `SMTP_HOST=mail      # or localhost
SMTP_PORT=${port}
SMTP_SECURE=false`;

/** Keys, values and `#` comments of a YAML or .env snippet, for colour only. */
function Highlighted({ code }: { code: string }) {
  return (
    <>
      {code.split("\n").map((line, index) => {
        const [body, comment] = line.split(/(?=\s#)/);
        const match = body.match(/^(\s*-?\s*)([\w.]+)([:=])(.*)$/);
        return (
          <span key={index}>
            {match ? (
              <>
                {match[1]}
                <span class={homeKey}>{match[2]}</span>
                {match[3]}
                <span class={homeValue}>{match[4]}</span>
              </>
            ) : (
              <span class={homeValue}>{body}</span>
            )}
            {comment && <span class={homeComment}>{comment}</span>}
            {"\n"}
          </span>
        );
      })}
    </>
  );
}

function Snippet({ name, code }: { name: string; code: string }) {
  const [copied, setCopied] = useState(false);
  // The Clipboard API only exists on secure origins (https, localhost): elsewhere, no button.
  const canCopy = typeof navigator !== "undefined" && !!navigator.clipboard;
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  };
  return (
    <div class={homeSnippet}>
      <div class={homeSnippetHead}>
        {name}
        {canCopy && (
          <button type="button" class={homeCopy} onClick={() => void copy()}>
            <CopyIcon size={14} />
            {copied ? "Copied" : "Copy"}
          </button>
        )}
      </div>
      <pre class={homeCode}>
        <Highlighted code={code} />
      </pre>
    </div>
  );
}

export function Home() {
  const { data } = useQuery<ServerConfig>({
    queryKey: ["config"],
    queryFn: () => apiFetch("api/config").then((res) => res.json()),
  });
  const host = window.location.hostname || "localhost";
  const port = data?.smtpPort ?? "1025";

  return (
    <div class={homePage}>
      <section class={`${stage} ${homeStage}`}>
        <div class={homeIntro}>
          <h1 class={homeTitle}>
            Send mail to{" "}
            <code>
              {host}:{port}
            </code>{" "}
            and read it here
          </h1>
          <p class={homeLead}>
            Nothing leaves your machine. Each message shows up in the list as it arrives, with its
            headers, source and attachments.
          </p>
          <dl class={homeFacts}>
            <div>
              <dt>Host</dt>
              <dd>{host}</dd>
            </div>
            <div>
              <dt>SMTP port</dt>
              <dd>{port}</dd>
            </div>
            {data?.options.faultRules && (
              <div>
                <dt>SMTP faults</dt>
                <dd>{data.options.faultRules}</dd>
              </div>
            )}
            {data && (
              <div>
                <dt>Version</dt>
                <dd>{data.version}</dd>
              </div>
            )}
          </dl>
        </div>
        <div class={homeSnippets}>
          <Snippet name="docker-compose.yml" code={COMPOSE} />
          <Snippet name=".env" code={env(port)} />
        </div>
      </section>
    </div>
  );
}
