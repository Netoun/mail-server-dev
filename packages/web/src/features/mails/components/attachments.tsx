import { Attachment } from "../../../types/mail.type";
import { DownloadIcon, FileIcon } from "../../../lib/icons";
import {
  attachmentChip,
  attachmentDownload,
  attachmentName,
  attachmentSize,
  attachmentsList,
} from "./attachments.css";

type AttachmentsProps = {
  attachments: Attachment[];
};

export const formatFileSize = (bytes: number): string => {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + " " + sizes[i];
};

/** Each attachment is a download link: name, size, and its content type on hover. */
export const Attachments = ({ attachments }: AttachmentsProps) => {
  if (!attachments || attachments.length === 0) return null;

  return (
    <ul class={attachmentsList} aria-label={`${attachments.length} attachments`}>
      {attachments.map((attachment) => (
        <li key={attachment.id} style={{ maxWidth: "100%" }}>
          <a
            class={attachmentChip}
            href={`api${attachment.file_url}`}
            download={attachment.filename}
            title={`Download ${attachment.filename} (${attachment.content_type})`}
          >
            <FileIcon />
            <span class={attachmentName}>{attachment.filename}</span>
            <span class={attachmentSize}>{formatFileSize(attachment.size_bytes)}</span>
            <span class={attachmentDownload}>
              <DownloadIcon />
            </span>
          </a>
        </li>
      ))}
    </ul>
  );
};
