import type { MailList } from "../types/mail.type";

/** The mail to open once `id` is deleted: the one below it, else the one above. The first of the
 * list when `id` is not in it (hidden by the search), undefined when no other mail is left. */
export function mailAfterDelete(mails: MailList, id: number): number | undefined {
  const index = mails.findIndex((mail) => mail.id === id);
  return (mails[index + 1] ?? mails[index - 1])?.id;
}
