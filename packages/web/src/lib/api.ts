import { QueryClient, useQuery } from "@tanstack/react-query";
import type { MailList } from "../types/mail.type";

export const queryClient = new QueryClient();

/** `GET /api/auth`. `mode` is null when the inbox is open, `basic` for the browser's dialog. */
export type AuthStatus = { mode: "session" | "basic" | null; authenticated: boolean };

export const authQueryKey = ["auth"];

export function useAuth() {
  return useQuery<AuthStatus>({
    queryKey: authQueryKey,
    queryFn: () => fetch("api/auth").then((res) => res.json()),
    staleTime: Infinity,
  });
}

/** `fetch` for the API. A 401 means the session ended (sign-out, server restart): re-reading
 * `/api/auth` brings the login page back. */
export async function apiFetch(input: string, init?: RequestInit): Promise<Response> {
  const res = await fetch(input, init);
  if (res.status === 401) void queryClient.invalidateQueries({ queryKey: authQueryKey });
  return res;
}

/** The mail list without HTML bodies: the sidebar and the home page share this cache entry. */
export const mailsQuery = {
  queryKey: ["mails"],
  queryFn: (): Promise<MailList> => apiFetch("api/mails?summary=true").then((res) => res.json()),
};
