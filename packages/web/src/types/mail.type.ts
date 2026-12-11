export type Attachment = {
  id: number;
  mail_id: number;
  filename: string;
  content_type: string;
  content_disposition: string | null;
  size_bytes: number;
  file_url: string;
  content_id: string | null;
};

export type MailHeader = {
  key: string;
  value: string;
};

export type Recipient = {
  address: string;
  name: string;
};

export type Mail = {
  id: number;
  from_address: string;
  from_name: string;
  to_address: string;
  to_name: string;
  to: Recipient[];
  cc: Recipient[];
  bcc: Recipient[];
  subject: string;
  html: string;
  text: string;
  date: string;
  is_read: boolean;
  attachments: Attachment[];
};

/** A mail as `GET /api/mails?summary=true` lists it: no HTML body, which `GET /api/mails/:id` returns. */
export type MailSummary = Omit<Mail, "html">;

export type MailList = MailSummary[];

export type MailCheck = {
  id: string;
  niveau: "error" | "warning" | "info";
  message: string;
  détail: string;
};
