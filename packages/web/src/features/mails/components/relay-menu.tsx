import { useState } from "preact/hooks";
import { relayButton, relayMenu } from "./relay-menu.css";

type RelayMenuProps = {
  mailId: string;
  /** False when the server has no `OUTGOING_HOST`: both actions are disabled. */
  enabled: boolean;
};

/** "Relay" sends the mail to its original recipients after a confirmation, "Relay to..." to a typed address. */
export const RelayMenu = ({ mailId, enabled }: RelayMenuProps) => {
  const [status, setStatus] = useState<{ ok: boolean; message: string } | null>(null);

  const relay = async (relayTo?: string) => {
    const suffix = relayTo ? `/${encodeURIComponent(relayTo)}` : "";
    try {
      const res = await fetch(`/api/mails/${mailId}/relay${suffix}`, { method: "POST" });
      if (res.ok) {
        setStatus({ ok: true, message: `Relayed${relayTo ? ` to ${relayTo}` : ""}` });
      } else {
        const detail = await res.text();
        setStatus({ ok: false, message: `Relay failed: ${detail || res.statusText}` });
      }
    } catch (err) {
      setStatus({ ok: false, message: `Relay failed: ${String(err)}` });
    }
  };

  const relayToOriginal = () => {
    if (window.confirm("Relay this mail to its original recipients?")) void relay();
  };
  const relayToAddress = () => {
    const address = window.prompt("Relay this mail to:")?.trim();
    if (address) void relay(address);
  };

  const title = enabled ? undefined : "Relay is not configured: set OUTGOING_HOST";
  return (
    <div class={relayMenu}>
      <button
        type="button"
        class={relayButton}
        disabled={!enabled}
        title={title}
        onClick={relayToOriginal}
      >
        Relay
      </button>
      <button
        type="button"
        class={relayButton}
        disabled={!enabled}
        title={title}
        onClick={relayToAddress}
      >
        Relay to...
      </button>
      {status && (
        <span role="status" data-ok={status.ok}>
          {status.message}
        </span>
      )}
    </div>
  );
};
