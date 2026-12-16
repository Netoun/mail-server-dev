import { MailList } from "../../../types/mail.type";
import { mailsListNote, mailsListStyles } from "./mails-list.css";
import { MailItem } from "./mail-item";
import { useEffect, useState } from "preact/hooks";

type MailsListProps = {
  data: MailList | undefined;
  isLoading: boolean;
  error: Error | null;
  emptyMessage?: string;
};

export const MailsList = ({ data, isLoading, error, emptyMessage }: MailsListProps) => {
  // "now" and the new-mail highlight depend on the clock: re-render every 30 s.
  const [, setTick] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => setTick((t) => t + 1), 30_000);
    return () => clearInterval(timer);
  }, []);

  if (isLoading) return <p class={mailsListNote}>Loading…</p>;
  if (error) return <p class={mailsListNote}>Could not load the mails.</p>;
  if (!data?.length) return <p class={mailsListNote}>{emptyMessage ?? "No mail yet."}</p>;

  return (
    <ul class={mailsListStyles}>
      {data.map((mail) => (
        <MailItem key={mail.id} mail={mail} />
      ))}
    </ul>
  );
};
