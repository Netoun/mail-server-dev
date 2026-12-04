import { basePath } from "../../../lib/base-path";
import { formatRecipients } from "../../../utils/recipients";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Mail, MailHeader } from "../../../types/mail.type";
import {
  mailDetailsContainer,
  mailHeader,
  mailMeta,
  mailSignature,
  mailFooter,
  mailHeaderContent,
  mailHeaderSubject,
  mailHeaderReplyTo,
  mailHeaderFrom,
  mailHeaderSubjectContainer,
  mailBodyContainer,
  mailDeleteButton,
} from "./mails-details.css";
import dayjs from "dayjs";
import { useLocation } from "preact-iso";
import { Attachments } from "../components/attachments";
import { MailBody, MailSource } from "../components/mail-body";
import { MailHeaders } from "../components/mail-headers";
import { RelayMenu } from "../components/relay-menu";
import type { ServerConfig } from "../../home/pages/home-page";
import { useState } from "preact/hooks";

type MailDetailsProps = {
  id: string;
};

export const MailDetails = ({ id }: MailDetailsProps) => {
  const queryClient = useQueryClient();
  const location = useLocation();
  const [tab, setTab] = useState<"mail" | "headers">("mail");
  const { data, isLoading, error } = useQuery<Mail>({
    queryKey: ["mail", id],
    queryFn: () => fetch(`api/mails/${id}`).then((res) => res.json()),
  });

  const config = useQuery<ServerConfig>({
    queryKey: ["config"],
    queryFn: () => fetch("api/config").then((res) => res.json()),
  });

  const { data: source } = useQuery<MailSource>({
    queryKey: ["mail", id, "source"],
    queryFn: async () => {
      const res = await fetch(`api/mails/${id}/source`);
      if (!res.ok) throw new Error("source not found");
      const bytes = await res.arrayBuffer();
      return { id: Number(id), text: new TextDecoder().decode(bytes), size: bytes.byteLength };
    },
  });

  const headers = useQuery<MailHeader[]>({
    queryKey: ["mail", id, "headers"],
    queryFn: () => fetch(`api/mails/${id}/headers`).then((res) => res.json()),
    enabled: tab === "headers",
  });

  const deleteMail = useMutation({
    mutationFn: () =>
      fetch(`api/mails/${id}`, {
        method: "DELETE",
      }),
    onSuccess: () => {
      window.dispatchEvent(new CustomEvent(`mail:delete:${id}`));
      queryClient.invalidateQueries({ queryKey: ["mails"] });
      location.route(`${basePath}/`);
    },
  });

  if (isLoading)
    return (
      <div class={mailDetailsContainer} style={{ textAlign: "center", padding: "2em" }}>
        Loading…
      </div>
    );
  if (error || !data)
    return (
      <div class={mailDetailsContainer} style={{ textAlign: "center", padding: "2em" }}>
        Error loading email.
      </div>
    );

  // Extract name and email
  const fromMatch = data.from_address.match(/^(.*)<(.*)>$/);
  const fromName = fromMatch ? fromMatch[1].trim() : data.from_address;
  const fromEmail = fromMatch ? fromMatch[2].trim() : data.from_address;

  return (
    <div class={mailDetailsContainer}>
      <div class={mailHeader}>
        <div class={mailHeaderContent}>
          <span class={mailHeaderFrom}>
            <strong>From :</strong> {fromName ?? fromEmail}
          </span>
          <span class={mailHeaderReplyTo}>
            <strong>To :</strong> {formatRecipients(data.to)}
          </span>
          {data.cc.length > 0 && (
            <span class={mailHeaderReplyTo}>
              <strong>Cc :</strong> {formatRecipients(data.cc)}
            </span>
          )}
          {data.bcc.length > 0 && (
            <span class={mailHeaderReplyTo}>
              <strong>Bcc :</strong> {formatRecipients(data.bcc)}
            </span>
          )}
        </div>
        <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
          <RelayMenu mailId={id} enabled={config.data?.options.relay ?? false} />
          <button class={mailDeleteButton} onClick={() => deleteMail.mutate()}>
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
            >
              <path
                d="M3 6h18"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <path
                d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <path
                d="M10 11v6"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <path
                d="M14 11v6"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </button>
        </div>
      </div>
      <div class={mailHeaderSubjectContainer}>
        <span class={mailHeaderSubject}>
          <strong>Subject :</strong> {data.subject}
        </span>
        <div class={mailMeta}>
          <span>{dayjs(data.date).format("DD/MM/YYYY HH:mm")}</span>
        </div>
      </div>
      <div role="tablist" aria-label="Mail sections" style={{ display: "flex", gap: 6 }}>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "mail"}
          onClick={() => setTab("mail")}
        >
          Mail
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "headers"}
          onClick={() => setTab("headers")}
        >
          Headers
        </button>
      </div>
      <div class={mailBodyContainer}>
        {tab === "mail" ? (
          <MailBody html={data.html} text={data.text} source={source} />
        ) : headers.data ? (
          <MailHeaders headers={headers.data} />
        ) : (
          <p>Loading…</p>
        )}
      </div>
      <Attachments attachments={data.attachments} />
      <div class={mailFooter}>
        <span>
          <strong>Signature :</strong>
        </span>
        <div class={mailSignature}>{fromName.split(" ")[0]}</div>
      </div>
    </div>
  );
};
