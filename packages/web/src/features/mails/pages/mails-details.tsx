import { basePath } from "../../../lib/base-path";
import { formatRecipients } from "../../../utils/recipients";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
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
import { filterMails } from "../../../utils/filter-mails";
import { mailAfterDelete } from "../../../utils/mail-after-delete";
import { useLocation } from "preact-iso";
import { useEffect, useLayoutEffect, useRef } from "preact/hooks";
import { Attachments, formatFileSize } from "../components/attachments";
import { MailBody, MailSource } from "../components/mail-body";
import { RelayMenu } from "../components/relay-menu";
import type { ServerConfig } from "../../home/pages/home-page";
import { apiFetch } from "../../../lib/api";
import { useSidebarStore } from "../../../lib/sidebar-store";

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

type Headers = { id: number; list: MailHeader[] };
type Checks = { id: number; list: MailCheck[] };

export const MailDetails = ({ id }: MailDetailsProps) => {
  const queryClient = useQueryClient();
  const location = useLocation();
  // Opening another mail keeps the current one on screen until the next one has loaded, instead
  // of swapping the page for "Loading…" and rebuilding the preview frame. The source and headers
  // are only shown once they belong to the mail on screen.
  const { data, isLoading, error } = useQuery<Mail>({
    queryKey: ["mail", id],
    queryFn: () => fetchJson(`api/mails/${id}`),
    retry,
    placeholderData: keepPreviousData,
  });

  const page = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    page.current?.closest("main")?.scrollTo(0, 0);
  }, [data?.id]);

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
    placeholderData: keepPreviousData,
  });

  const { data: headers } = useQuery<Headers>({
    queryKey: ["mail", id, "headers"],
    queryFn: async () => ({
      id: Number(id),
      list: await fetchJson<MailHeader[]>(`api/mails/${id}/headers`),
    }),
    retry,
    placeholderData: keepPreviousData,
  });

  const { data: checks } = useQuery<Checks>({
    queryKey: ["mail", id, "checks"],
    queryFn: async () => ({
      id: Number(id),
      list: await fetchJson<MailCheck[]>(`api/mails/${id}/checks`),
    }),
    retry,
    placeholderData: keepPreviousData,
  });

  // Actions use the mail on screen, which is the previous one while the next one loads.
  const deleteMail = useMutation({
    mutationFn: ({ mailId }: { mailId: number; nextId?: number }) =>
      apiFetch(`api/mails/${mailId}`, {
        method: "DELETE",
      }),
    onSuccess: (_, { mailId, nextId }) => {
      window.dispatchEvent(new CustomEvent(`mail:delete:${mailId}`));
      queryClient.invalidateQueries({ queryKey: ["mails"] });
      location.route(nextId === undefined ? `${basePath}/` : `${basePath}/mail/${nextId}`);
    },
  });
  // The next mail is picked on click: the delete event can refresh the list before the answer.
  const onDelete = (mailId: number) => {
    const mails = queryClient.getQueryData<MailList>(["mails"]) ?? [];
    const listed = filterMails(mails, useSidebarStore.getState().search);
    deleteMail.mutate({ mailId, nextId: mailAfterDelete(listed, mailId) });
  };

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
  const mailSource = source?.id === data.id ? source : undefined;
  const mailHeaders = headers?.id === data.id ? headers.list : undefined;
  const mailChecks = checks?.id === data.id ? checks.list : undefined;

  return (
    <article ref={page} class={detailsPage}>
      <div class={detailsHead}>
        <h1 class={detailsSubject}>{data.subject || "(no subject)"}</h1>
        <RelayMenu mailId={String(data.id)} enabled={config.data?.options.relay ?? false}>
          <button type="button" class={btnDanger} onClick={() => onDelete(data.id)}>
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
        {mailSource && (
          <div>
            <dt class={fieldLabel}>Size</dt>
            <dd class={mono}>{formatFileSize(mailSource.size)}</dd>
          </div>
        )}
      </dl>
      <MailBody
        mailId={data.id}
        html={data.html}
        text={data.text}
        source={mailSource}
        headers={mailHeaders}
        checks={mailChecks}
      />
      <Attachments attachments={data.attachments} />
    </article>
  );
};
