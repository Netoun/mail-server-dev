import { basePath } from "../../../lib/base-path";
import { formatRecipients } from "../../../utils/recipients";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Mail, MailCheck, MailHeader, MailList } from "../../../types/mail.type";
import {
  detailsPage,
  detailsHead,
  detailsSubject,
  detailsMeta,
  detailsSub,
  detailsNote,
} from "./mails-details.css";
import { btnDanger, fieldLabel, mono } from "../../../lib/ui.css";
import { TrashIcon } from "../../../lib/icons";
import { formatReceived } from "../../../utils/date";
import { useLocation } from "preact-iso";
import { useEffect } from "preact/hooks";
import { Attachments, formatFileSize } from "../components/attachments";
import { MailBody, MailSource } from "../components/mail-body";
import { RelayMenu } from "../components/relay-menu";
import type { ServerConfig } from "../../home/pages/home-page";
import { apiFetch } from "../../../lib/api";

type MailDetailsProps = {
  id: string;
};

/** A deleted or unknown mail answers 404: it is not retried, so the page says so at once. */
class NotFoundError extends Error {}

const fetchJson = async <T,>(url: string): Promise<T> => {
  const res = await apiFetch(url);
  if (res.status === 404) throw new NotFoundError(url);
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
  return res.json();
};

const retry = (count: number, error: Error) => !(error instanceof NotFoundError) && count < 3;

export const MailDetails = ({ id }: MailDetailsProps) => {
  const queryClient = useQueryClient();
  const location = useLocation();
  const { data, isLoading, error } = useQuery<Mail>({
    queryKey: ["mail", id],
    queryFn: () => fetchJson(`api/mails/${id}`),
    retry,
  });

  // Opening a mail marks it read on the server: mirror that in the list and the tab title.
  useEffect(() => {
    if (!data) return;
    queryClient.setQueryData<MailList>(["mails"], (old) =>
      old?.map((m) => (m.id === data.id && !m.is_read ? { ...m, is_read: true } : m)),
    );
  }, [data, queryClient]);

  const config = useQuery<ServerConfig>({
    queryKey: ["config"],
    queryFn: () => fetchJson("api/config"),
  });

  const { data: source } = useQuery<MailSource>({
    queryKey: ["mail", id, "source"],
    queryFn: async () => {
      const res = await apiFetch(`api/mails/${id}/source`);
      if (!res.ok) throw new NotFoundError("source not found");
      const bytes = await res.arrayBuffer();
      return { id: Number(id), text: new TextDecoder().decode(bytes), size: bytes.byteLength };
    },
    retry,
  });

  const headers = useQuery<MailHeader[]>({
    queryKey: ["mail", id, "headers"],
    queryFn: () => fetchJson(`api/mails/${id}/headers`),
    retry,
  });

  const checks = useQuery<MailCheck[]>({
    queryKey: ["mail", id, "checks"],
    queryFn: () => fetchJson(`api/mails/${id}/checks`),
    retry,
  });

  const deleteMail = useMutation({
    mutationFn: () =>
      apiFetch(`api/mails/${id}`, {
        method: "DELETE",
      }),
    onSuccess: () => {
      window.dispatchEvent(new CustomEvent(`mail:delete:${id}`));
      queryClient.invalidateQueries({ queryKey: ["mails"] });
      location.route(`${basePath}/`);
    },
  });

  if (isLoading) return <p class={detailsNote}>Loading…</p>;
  if (error || !data)
    return (
      <p class={detailsNote}>
        {error instanceof NotFoundError
          ? "This mail no longer exists. It was probably deleted."
          : "Could not load this mail."}
      </p>
    );

  const received = formatReceived(new Date(data.date));

  return (
    <article class={detailsPage}>
      <div class={detailsHead}>
        <h1 class={detailsSubject}>{data.subject || "(no subject)"}</h1>
        <RelayMenu mailId={id} enabled={config.data?.options.relay ?? false}>
          <button type="button" class={btnDanger} onClick={() => deleteMail.mutate()}>
            <TrashIcon />
            Delete
          </button>
        </RelayMenu>
      </div>
      <dl class={detailsMeta}>
        <div>
          <dt class={fieldLabel}>From</dt>
          <dd>
            {data.from_name || <span class={mono}>{data.from_address}</span>}
            {data.from_name && <span class={detailsSub}>{data.from_address}</span>}
          </dd>
        </div>
        <div>
          <dt class={fieldLabel}>To</dt>
          <dd class={mono}>{formatRecipients(data.to)}</dd>
        </div>
        {data.cc.length > 0 && (
          <div>
            <dt class={fieldLabel}>Cc</dt>
            <dd class={mono}>{formatRecipients(data.cc)}</dd>
          </div>
        )}
        {data.bcc.length > 0 && (
          <div>
            <dt class={fieldLabel}>Bcc</dt>
            <dd class={mono}>{formatRecipients(data.bcc)}</dd>
          </div>
        )}
        <div>
          <dt class={fieldLabel}>Received</dt>
          <dd>
            <time dateTime={data.date}>{received.at}</time>
            <span class={detailsSub}>{received.ago}</span>
          </dd>
        </div>
        {source && (
          <div>
            <dt class={fieldLabel}>Size</dt>
            <dd class={mono}>{formatFileSize(source.size)}</dd>
          </div>
        )}
      </dl>
      <MailBody
        html={data.html}
        text={data.text}
        source={source}
        headers={headers.data}
        checks={checks.data}
      />
      <Attachments attachments={data.attachments} />
    </article>
  );
};
