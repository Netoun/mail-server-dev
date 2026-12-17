import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "preact/hooks";
import type { TargetedKeyboardEvent } from "preact";
import { CheckIcon, CopyIcon, PlusIcon } from "../../../lib/icons";
import {
  homeActivity,
  homeChip,
  homeChips,
  homeCmd,
  homeCode,
  homeComment,
  homeCopy,
  homeCopyLabel,
  homeKey,
  homeLead,
  homeLine,
  homeLineAdded,
  homePage,
  homeTab,
  homeTabs,
  homeTitle,
  homeValue,
  homeWarning,
  homeWindow,
} from "./home-page.css";
import { apiFetch, mailsQuery, useAuth } from "../../../lib/api";
import { basePath } from "../../../lib/base-path";
import { useSettingsStore } from "../../../lib/settings-store";
import { formatListTime } from "../../../utils/date";

export type ServerConfig = {
  version: string;
  smtpPort: string;
  apiPort: string;
  options: {
    staticDir: string;
    relay: boolean;
    autoRelay?: boolean;
    smtpTls?: boolean;
    smtpAuth?: boolean;
    faultRules?: string | null;
  };
};

type Language = "yaml" | "env" | "shell";

/** Keys, values and `#` comments of a YAML or .env line. */
function KeyValueLine({ line }: { line: string }) {
  const [body, comment] = line.split(/(?=\s#)/);
  const match = body.match(/^(\s*-?\s*)([\w.]+)([:=])(.*)$/);
  return (
    <>
      {body.trimStart().startsWith("#") ? (
        <span class={homeComment}>{body}</span>
      ) : match ? (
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
    </>
  );
}

/** The command, its flags, quoted strings and `#` comments of a shell line. */
function ShellLine({ line }: { line: string }) {
  if (line.trimStart().startsWith("#")) return <span class={homeComment}>{line}</span>;
  return (
    <>
      {line.split(/('[^']*'|"[^"]*"|\s+)/).map((token, index) =>
        /^['"]/.test(token) ? (
          <span key={index} class={homeValue}>
            {token}
          </span>
        ) : /^--?[a-zA-Z]/.test(token) ? (
          <span key={index} class={homeKey}>
            {token}
          </span>
        ) : token === "curl" ? (
          <span key={index} class={homeCmd}>
            {token}
          </span>
        ) : (
          token
        ),
      )}
    </>
  );
}

/** Colour only: the snippets are short and their shapes known. Lines that were not in the
 * previous version of the snippet are marked, so a ticked option shows what it added. */
function Highlighted({
  code,
  language,
  previous,
}: {
  code: string;
  language: Language;
  previous?: string;
}) {
  const before = new Set(previous?.split("\n"));
  const seen = new Map<string, number>();
  return (
    <>
      {code.split("\n").map((line) => {
        const count = (seen.get(line) ?? 0) + 1;
        seen.set(line, count);
        const added = previous !== undefined && line.trim() !== "" && !before.has(line);
        return (
          <span key={`${line}\u0000${count}`} class={`${homeLine} ${added ? homeLineAdded : ""}`}>
            {line === "" ? " " : null}
            {language === "shell" ? <ShellLine line={line} /> : <KeyValueLine line={line} />}
          </span>
        );
      })}
    </>
  );
}

function CopyButton({ code }: { code: string }) {
  const [copied, setCopied] = useState(false);
  // The Clipboard API only exists on secure origins (https, localhost): elsewhere, no button.
  if (typeof navigator === "undefined" || !navigator.clipboard) return null;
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
    <button
      type="button"
      class={homeCopy}
      aria-label={copied ? "Copied" : "Copy"}
      onClick={() => void copy()}
    >
      {copied ? <CheckIcon size={14} /> : <CopyIcon size={14} />}
      <span class={homeCopyLabel}>{copied ? "Copied" : "Copy"}</span>
    </button>
  );
}

type Snippet = { id: string; label: string; language: Language; code: string };

type Options = {
  webLogin: boolean;
  smtpLogin: boolean;
  smtpTls: boolean;
  relay: boolean;
  autoRelay: boolean;
  persist: boolean;
  shared: boolean;
};

/** Each option names the tabs whose snippet it changes: a tab shows only those. */
const OPTIONS: { key: keyof Options; label: string; adds: string; tabs: string[] }[] = [
  {
    key: "smtpLogin",
    label: "SMTP login",
    adds: "INCOMING_USER, INCOMING_PASS",
    tabs: ["env", "send", "compose"],
  },
  {
    key: "smtpTls",
    label: "TLS",
    adds: "INCOMING_SECURE and a certificate",
    tabs: ["env", "send", "compose"],
  },
  { key: "webLogin", label: "Inbox login", adds: "WEB_USER, WEB_PASS", tabs: ["read", "compose"] },
  {
    key: "shared",
    label: "Open to the network",
    adds: "ports on every interface",
    tabs: ["compose"],
  },
  { key: "persist", label: "Keep mail", adds: "DATA_DIR and a volume", tabs: ["compose"] },
  {
    key: "relay",
    label: "Relay",
    adds: "OUTGOING_HOST, OUTGOING_PORT, OUTGOING_SECURE, OUTGOING_USER, OUTGOING_PASS",
    tabs: ["compose"],
  },
  { key: "autoRelay", label: "Auto-relay", adds: "AUTO_RELAY", tabs: ["compose"] },
];

// Placeholder credentials, the same in every snippet so they work together once copied.
const WEB = { user: "admin", pass: "change-me" };
const SMTP = { user: "app", pass: "change-me" };

function compose(o: Options) {
  const env: string[] = [];
  if (o.webLogin) env.push(`WEB_USER: ${WEB.user}`, `WEB_PASS: ${WEB.pass}`);
  if (o.persist) env.push("DATA_DIR: /data");
  if (o.smtpLogin) env.push(`INCOMING_USER: ${SMTP.user}`, `INCOMING_PASS: ${SMTP.pass}`);
  if (o.smtpTls)
    env.push(
      'INCOMING_SECURE: "true"',
      "INCOMING_CERT: /certs/cert.pem",
      "INCOMING_KEY: /certs/key.pem",
    );
  if (o.relay)
    env.push(
      "OUTGOING_HOST: smtp.example.com",
      'OUTGOING_PORT: "465"',
      'OUTGOING_SECURE: "true"',
      "OUTGOING_USER: relay@example.com",
      "OUTGOING_PASS: change-me",
    );
  if (o.autoRelay) env.push('AUTO_RELAY: "true"');
  const volumes = [
    ...(o.persist ? ["- mail-data:/data"] : []),
    ...(o.smtpTls ? ["- ./certs:/certs:ro"] : []),
  ];
  // Bound to 127.0.0.1 unless other machines need the inbox, as the README advises.
  const bind = o.shared ? "" : "127.0.0.1:";
  return [
    "services:",
    "  mail:",
    "    image: netoun/mail-server-dev",
    ...(env.length ? ["    environment:", ...env.map((line) => `      ${line}`)] : []),
    ...(volumes.length ? ["    volumes:", ...volumes.map((line) => `      ${line}`)] : []),
    "    ports:",
    `      - "${bind}1080:1080"  # inbox and API`,
    `      - "${bind}1025:1025"  # SMTP`,
    ...(o.persist ? ["volumes:", "  mail-data:"] : []),
  ].join("\n");
}

function snippetsFor(o: Options, host: string, port: string, origin: string): Snippet[] {
  const env = [
    `SMTP_HOST=mail      # or ${host}`,
    `SMTP_PORT=${port}`,
    `SMTP_SECURE=${o.smtpTls}`,
    ...(o.smtpTls ? ["# a self-signed certificate: let the client accept it"] : []),
    ...(o.smtpLogin
      ? [`SMTP_USER=${SMTP.user}`, `SMTP_PASS=${SMTP.pass}`]
      : ["# any SMTP_USER and SMTP_PASS work, or none"]),
  ].join("\n");
  const send = [
    `curl ${o.smtpTls ? "smtps" : "smtp"}://${host}:${port} \\`,
    ...(o.smtpTls ? ["  --insecure \\"] : []),
    ...(o.smtpLogin ? [`  --user '${SMTP.user}:${SMTP.pass}' \\`] : []),
    "  --mail-from app@example.com \\",
    "  --mail-rcpt you@example.com \\",
    "  --upload-file - <<'EOF'",
    "From: app@example.com",
    "To: you@example.com",
    "Subject: Hello from curl",
    "",
    "It works.",
    "EOF",
  ].join("\n");
  const curl = o.webLogin ? `curl -u '${WEB.user}:${WEB.pass}'` : "curl";
  const read = [
    "# Newest first; any field filters, nested ones with a dot",
    `${curl} '${origin}/api/mails?to.address=you@example.com'`,
    "",
    "# One mail as JSON, then its raw source",
    `${curl} ${origin}/api/mails/$ID`,
    `${curl} ${origin}/api/mails/$ID/source`,
    "",
    "# Empty the inbox between tests",
    `${curl} -X DELETE ${origin}/api/mails`,
  ].join("\n");
  return [
    { id: "env", label: ".env", language: "env", code: env },
    { id: "compose", label: "Compose", language: "yaml", code: compose(o) },
    { id: "send", label: "Send a test", language: "shell", code: send },
    { id: "read", label: "Read in tests", language: "shell", code: read },
  ];
}

/** What came in so far, with a link to the latest mail. */
function Activity() {
  const { data } = useQuery(mailsQuery);
  if (!data) return <p class={homeActivity}>&nbsp;</p>;
  if (data.length === 0)
    return <p class={homeActivity}>No mail yet: the Send a test tab below sends one with curl.</p>;
  const latest = data[0];
  const unread = data.filter((mail) => !mail.is_read).length;
  return (
    <p class={homeActivity}>
      {data.length} {data.length === 1 ? "mail" : "mails"}
      {unread > 0 && `, ${unread} unread`}. Latest:{" "}
      <a href={`${basePath}/mail/${latest.id}`}>{latest.subject || "(no subject)"}</a>, received{" "}
      <time dateTime={latest.date}>{formatListTime(new Date(latest.date))}</time>
    </p>
  );
}

const LOCAL_HOSTS = ["", "localhost", "127.0.0.1", "[::1]"];

/** The dark setup window: the options a tab's snippet depends on sit above it, start as this
 * server runs, and rewrite every snippet; arrow keys move between the tabs. */
function SetupWindow({ config, webLogin }: { config: ServerConfig; webLogin: boolean }) {
  const [options, setOptions] = useState<Options>(() => ({
    smtpLogin: !!config.options.smtpAuth,
    smtpTls: !!config.options.smtpTls,
    webLogin,
    shared: !LOCAL_HOSTS.includes(window.location.hostname),
    persist: false,
    relay: config.options.relay,
    autoRelay: !!config.options.autoRelay,
  }));
  const toggle = (key: keyof Options) =>
    setOptions((o) => ({
      ...o,
      [key]: !o[key],
      // Every mail is relayed through the outgoing server, so one needs the other.
      ...(key === "autoRelay" && !o.autoRelay ? { relay: true } : {}),
      ...(key === "relay" && o.relay ? { autoRelay: false } : {}),
    }));

  const host = window.location.hostname || "localhost";
  const snippets = snippetsFor(
    options,
    host,
    config.smtpPort,
    `${window.location.origin}${basePath}`,
  );
  const [current, setCurrent] = useState(snippets[0].id);
  const snippet = snippets.find((s) => s.id === current) ?? snippets[0];
  // The last version of each snippet the window showed, to mark the lines an option adds.
  const shown = useRef<Record<string, string>>({});
  const previous = shown.current[snippet.id];
  useEffect(() => {
    shown.current[snippet.id] = snippet.code;
  });

  const onKeyDown = (event: TargetedKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
    const step = event.key === "ArrowRight" ? 1 : -1;
    const index = snippets.findIndex((s) => s.id === snippet.id);
    const next = snippets[(index + step + snippets.length) % snippets.length];
    setCurrent(next.id);
    event.currentTarget.querySelector<HTMLElement>(`#tab-${next.id}`)?.focus();
  };

  return (
    <div class={homeWindow}>
      <div class={homeTabs} role="tablist" aria-label="Setup snippets" onKeyDown={onKeyDown}>
        {snippets.map((s) => (
          <button
            key={s.id}
            id={`tab-${s.id}`}
            type="button"
            role="tab"
            class={homeTab}
            aria-selected={s.id === snippet.id}
            aria-controls="snippet-panel"
            tabIndex={s.id === snippet.id ? 0 : -1}
            onClick={() => setCurrent(s.id)}
          >
            {s.label}
          </button>
        ))}
        <CopyButton code={snippet.code} />
      </div>
      <div class={homeChips} role="group" aria-label="Options">
        {OPTIONS.filter((option) => option.tabs.includes(snippet.id)).map(
          ({ key, label, adds }) => (
            <button
              key={key}
              type="button"
              class={homeChip}
              aria-pressed={options[key]}
              title={`Adds ${adds}`}
              onClick={() => toggle(key)}
            >
              {options[key] ? <CheckIcon size={12} /> : <PlusIcon size={12} />}
              {label}
            </button>
          ),
        )}
        {snippet.id === "compose" && options.shared && !options.webLogin && (
          <p class={homeWarning}>Anyone on the network reads the captured mail: add Inbox login.</p>
        )}
      </div>
      <pre
        id="snippet-panel"
        class={homeCode}
        role="tabpanel"
        aria-labelledby={`tab-${snippet.id}`}
        tabIndex={0}
      >
        <Highlighted code={snippet.code} language={snippet.language} previous={previous} />
      </pre>
    </div>
  );
}

export function Home() {
  const { data } = useQuery<ServerConfig>({
    queryKey: ["config"],
    queryFn: () => apiFetch("api/config").then((res) => res.json()),
  });
  const { data: auth } = useAuth();
  const { isLoading: mailsLoading } = useQuery(mailsQuery);
  const openNewMail = useSettingsStore((s) => s.openNewMail);
  // Rendered once the real settings are known, so no default port flashes first. With Auto-open,
  // the sidebar may replace this page with the latest mail as soon as the list is there.
  if (!data || !auth || (openNewMail && mailsLoading)) return null;

  const host = window.location.hostname || "localhost";

  return (
    <div class={homePage}>
      <h1 class={homeTitle}>
        Send mail to{" "}
        <code>
          {host}:{data.smtpPort}
        </code>{" "}
        and read it here
      </h1>
      <p class={homeLead}>
        Each message sent to this server shows up in the list as it arrives, with its headers,
        source and attachments.
      </p>
      <Activity />
      {data.options.faultRules && (
        <p class={homeActivity}>
          <span>SMTP faults</span> injected from <code>{data.options.faultRules}</code>
        </p>
      )}
      <SetupWindow config={data} webLogin={auth.mode != null} />
    </div>
  );
}
