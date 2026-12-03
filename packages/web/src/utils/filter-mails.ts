import { MailList } from "../types/mail.type";

export function filterMails(mails: MailList, query: string): MailList {
  const needle = query.trim().toLowerCase();
  if (!needle) return mails;
  return mails.filter((mail) =>
    [
      mail.subject,
      mail.from_name,
      mail.from_address,
      mail.to_name,
      mail.to_address,
      ...[...(mail.to ?? []), ...(mail.cc ?? []), ...(mail.bcc ?? [])].flatMap((r) => [
        r.name,
        r.address,
      ]),
      mail.text,
    ].some((field) => field?.toLowerCase().includes(needle)),
  );
}
