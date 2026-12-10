import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { SendIcon } from "../../../lib/icons";
import { btnOutline } from "../../../lib/ui.css";
import { relayButtons, relayCode, relayMenu, relayNote } from "./relay-menu.css";
import { apiFetch } from "../../../lib/api";

type RelayMenuProps = {
  mailId: string;
  /** False when the server has no `OUTGOING_HOST`: both actions are disabled. */
  enabled: boolean;
  /** Other actions shown in the same row, after the relay buttons. */
  children?: ComponentChildren;
};

/** "Relay" sends the mail to its original recipients after a confirmation, "Relay to..." to a typed address. */
export const RelayMenu = ({ mailId, enabled, children }: RelayMenuProps) => {
  const [status, setStatus] = useState<{ ok: boolean; message: string } | null>(null);

  const relay = async (relayTo?: string) => {
    const suffix = relayTo ? `/${encodeURIComponent(relayTo)}` : "";
    try {
      const res = await apiFetch(`api/mails/${mailId}/relay${suffix}`, { method: "POST" });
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
      <div class={relayButtons}>
        <button
          type="button"
          class={btnOutline}
          disabled={!enabled}
          title={title}
          onClick={relayToOriginal}
        >
          <SendIcon />
          Relay
        </button>
        <button
          type="button"
          class={btnOutline}
          disabled={!enabled}
          title={title}
          onClick={relayToAddress}
        >
          Relay to...
        </button>
        {children}
      </div>
      {status ? (
        <span class={relayNote} role="status" data-ok={status.ok}>
          {status.message}
        </span>
      ) : (
        !enabled && (
          <span class={relayNote}>
            Relay needs <code class={relayCode}>OUTGOING_HOST</code>
          </span>
        )
      )}
    </div>
  );
};
