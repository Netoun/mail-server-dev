import { MailList } from "../../../types/mail.type";
import { mailsListNote, mailsListStyles } from "./mails-list.css";
import { MailItem } from "./mail-item";
import { useEffect, useRef, useState } from "preact/hooks";

type MailsListProps = {
  data: MailList | undefined;
  isLoading: boolean;
  error: Error | null;
  emptyMessage?: string;
};

export const MailsList = ({ data, isLoading, error, emptyMessage }: MailsListProps) => {
  const [mails, setMails] = useState(data || []);
  const timeoutRef = useRef<number | null>(null);

  useEffect(() => {
    setMails(data || []);
  }, [data]);

  // "now" and the new-mail highlight depend on the clock: re-render every 30 s.
  const [, setTick] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => setTick((t) => t + 1), 30_000);
    return () => clearInterval(timer);
  }, []);

  useEffect(() => {
    const handler = (e: CustomEvent) => {
      const id = String(e.detail.id);
      timeoutRef.current = window.setTimeout(() => {
        setMails((mails) => mails.filter((m) => String(m.id) !== id));
      }, 300);
    };
    window.addEventListener("mail:delete", handler as EventListener);
    return () => {
      window.removeEventListener("mail:delete", handler as EventListener);
      if (timeoutRef.current) clearTimeout(timeoutRef.current);
    };
  }, []);

  if (isLoading) return <p class={mailsListNote}>Loading…</p>;
  if (error) return <p class={mailsListNote}>Could not load the mails.</p>;
  if (mails.length === 0) return <p class={mailsListNote}>{emptyMessage ?? "No mail yet."}</p>;

  return (
    <ul class={mailsListStyles}>
      {mails?.map((mail) => (
        <MailItem key={mail.id} mail={mail} />
      ))}
    </ul>
  );
};
