import { useQuery } from "@tanstack/react-query";
import { homePageStyles } from "./home-page.css";

export type ServerConfig = {
  version: string;
  smtpPort: string;
  apiPort: string;
  options: { staticDir: string; relay: boolean };
};

export function Home() {
  const { data } = useQuery<ServerConfig>({
    queryKey: ["config"],
    queryFn: () => fetch("/api/config").then((res) => res.json()),
  });
  const host = window.location.hostname || "localhost";

  return (
    <div class={homePageStyles}>
      <h1>Now receiving all emails on port {data?.smtpPort ?? "…"}</h1>
      {data && (
        <>
          <p>Version {data.version}</p>
          <p>SMTP client settings:</p>
          <dl>
            <dt>Host</dt>
            <dd>
              <code>{host}</code>
            </dd>
            <dt>Port</dt>
            <dd>
              <code>{data.smtpPort}</code>
            </dd>
          </dl>
        </>
      )}
    </div>
  );
}
