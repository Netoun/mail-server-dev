import type { Recipient } from "../types/mail.type";

const formatRecipient = ({ address, name }: Recipient) => (name ? `${name} <${address}>` : address);

export const formatRecipients = (recipients: Recipient[]) =>
  recipients.map(formatRecipient).join(", ");

/** First recipient, then « +N » for the others (list view). */
export const toSummary = (recipients: Recipient[]) => {
  const [first, ...others] = recipients;
  if (!first) return "";
  return others.length > 0
    ? `${first.name || first.address} +${others.length}`
    : first.name || first.address;
};
