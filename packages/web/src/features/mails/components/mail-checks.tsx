import type { MailCheck } from "../../../types/mail.type";
import { checkDetail, checkItem, checkLevel, checkLevelError, checksList } from "./mail-checks.css";

type MailChecksProps = {
  checks: MailCheck[];
};

const LEVELS = { error: "Error", warning: "Warning", info: "Info" } as const;

export const MailChecks = ({ checks }: MailChecksProps) => {
  if (checks.length === 0) return <p>No issue found by the static checks.</p>;

  return (
    <ul class={checksList}>
      {checks.map((check) => (
        <li key={check.id} class={checkItem}>
          <span class={`${checkLevel} ${check.niveau === "error" ? checkLevelError : ""}`}>
            {LEVELS[check.niveau]}
          </span>
          <span>{check.message}</span>
          {check.détail && <pre class={checkDetail}>{check.détail}</pre>}
        </li>
      ))}
    </ul>
  );
};
