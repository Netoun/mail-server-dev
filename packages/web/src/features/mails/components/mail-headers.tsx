import type { MailHeader } from "../../../types/mail.type";
import { headerKey, headersTable, headerValue } from "./mail-headers.css";

type MailHeadersProps = {
  headers: MailHeader[];
};

export const MailHeaders = ({ headers }: MailHeadersProps) => {
  if (headers.length === 0) return <p>No headers stored for this mail.</p>;

  return (
    <table class={headersTable}>
      <tbody>
        {headers.map((header, index) => (
          <tr key={index}>
            <th scope="row" class={headerKey}>
              {header.key}
            </th>
            <td class={headerValue}>{header.value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
};
