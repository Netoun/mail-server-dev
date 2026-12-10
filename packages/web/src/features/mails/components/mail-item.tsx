import { basePath } from "../../../lib/base-path";
import { MailList, MailSummary } from "../../../types/mail.type";
import {
  mailStyles,
  mailLink,
  mailUnread,
  mailSender,
  mailDate,
  mailSubject,
  mailTo,
  mailToText,
  mailAttachments,
  mailPreview,
  mailFadeOut,
} from "./mail-item.css";
import { ClipIcon } from "../../../lib/icons";
import { useLocation } from "preact-iso";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "preact/hooks";
import { formatListTime, isJustArrived } from "../../../utils/date";
import { toSummary } from "../../../utils/recipients";
import { useSidebarStore } from "../../../lib/sidebar-store";

export type MailItemProps = {
  mail: MailSummary;
};

export const MailItem = ({ mail }: MailItemProps) => {
  const location = useLocation();
  const queryClient = useQueryClient();
  const { closeSidebar } = useSidebarStore();
  const isActive = useMemo(
    () => location.url === `${basePath}/mail/${mail.id}`,
    [location.url, mail.id],
  );

  const received = new Date(mail.date);
  const date = formatListTime(received);

  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    const eventName = `mail:delete:${mail.id}`;
    const onDelete = () => setDeleting(true);
    window.addEventListener(eventName, onDelete);
    return () => window.removeEventListener(eventName, onDelete);
  }, [mail.id]);

  const href = `${basePath}/mail/${mail.id}`;
  const attachments = mail.attachments?.length ?? 0;

  // A real link: keyboard focus, Enter, middle-click and "open in new tab" all work. The
  // LocationProvider routes the plain click.
  return (
    <li
      class={`${mailStyles} ${deleting ? mailFadeOut : ""}`}
      data-read={mail.is_read}
      data-active={isActive}
      data-new={!mail.is_read && isJustArrived(received)}
    >
      <a
        class={mailLink}
        href={href}
        aria-current={isActive ? "page" : undefined}
        onClick={() => {
          queryClient.setQueryData<MailList>(["mails"], (old) =>
            old?.map((m) => (m.id === mail.id ? { ...m, is_read: true } : m)),
          );
          closeSidebar();
        }}
      >
        <i class={mailUnread} />
        <span class={mailSender}>{mail.from_name || mail.from_address}</span>
        <time class={mailDate} dateTime={mail.date}>
          {date}
        </time>
        <span class={mailSubject}>{mail.subject || "(no subject)"}</span>
        <span class={mailTo}>
          <span class={mailToText}>{toSummary(mail.to)}</span>
          {attachments > 0 && (
            <span
              class={mailAttachments}
              aria-label={`${attachments} attachment${attachments > 1 ? "s" : ""}`}
            >
              <ClipIcon size={13} />
              {attachments}
            </span>
          )}
        </span>
        {mail.text && <span class={mailPreview}>{mail.text.replace(/\s+/g, " ").trim()}</span>}
      </a>
    </li>
  );
};
