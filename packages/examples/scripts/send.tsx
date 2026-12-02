import { render } from "@react-email/render";
import nodemailer from "nodemailer";
import type { ReactElement } from "react";

import { InvoiceEmail } from "../emails/invoice";
import { MagicLinkEmail } from "../emails/magic-link";
import { WelcomeEmail } from "../emails/welcome";

interface Sample {
  subject: string;
  element: ReactElement;
  attachments?: nodemailer.SendMailOptions["attachments"];
}

const samples: Record<string, Sample> = {
  welcome: { subject: "Welcome to Acme", element: <WelcomeEmail /> },
  "magic-link": { subject: "Your Acme sign-in link", element: <MagicLinkEmail /> },
  invoice: {
    subject: "Acme invoice INV-0042",
    element: <InvoiceEmail />,
    attachments: [
      {
        filename: "INV-0042.csv",
        content: "item,amount\nPro plan monthly,29.00\nExtra seats (2),10.00\n",
        contentType: "text/csv",
      },
      {
        filename: "INV-0042.json",
        content: JSON.stringify({ number: "INV-0042", total: 39 }, null, 2),
        contentType: "application/json",
      },
    ],
  },
};

const transporter = nodemailer.createTransport({
  host: process.env.SMTP_HOST ?? "127.0.0.1",
  port: Number(process.env.SMTP_PORT ?? 1025),
  secure: false,
  tls: { rejectUnauthorized: false },
});

const requested = process.argv[2] ?? "all";
const names = requested === "all" ? Object.keys(samples) : [requested];

for (const name of names) {
  const sample = samples[name];
  if (!sample) {
    console.error(`Unknown sample "${name}". Use one of: all, ${Object.keys(samples).join(", ")}`);
    process.exit(1);
  }
  const info = await transporter.sendMail({
    from: "Acme <noreply@example.com>",
    to: "ada@example.com",
    subject: sample.subject,
    html: await render(sample.element),
    text: await render(sample.element, { plainText: true }),
    attachments: sample.attachments,
  });
  console.log(`${name}: sent ${info.messageId}`);
}
