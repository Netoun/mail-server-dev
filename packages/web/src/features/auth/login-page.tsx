import { useEffect, useRef, useState } from "preact/hooks";
import type { TargetedSubmitEvent } from "preact";
import { queryClient } from "../../lib/api";
import { Mark } from "../../lib/icons";
import { btnPrimary, liveDot, stage } from "../../lib/ui.css";
import {
  loginBrand,
  loginCard,
  loginError,
  loginField,
  loginForm,
  loginHint,
  loginInput,
  loginLabel,
  loginMain,
  loginRoot,
  loginSubmit,
  loginSuffix,
  loginTitle,
  loginShowcase,
  showcaseAccent,
  showcaseAvatar,
  showcaseFrom,
  showcaseKicker,
  showcaseList,
  showcaseMail,
  showcaseSubject,
  showcaseTime,
  showcaseTitle,
} from "./login-page.css";

const SAMPLE_MAILS = [
  { from: "Acme", subject: "Welcome to Acme, Dana", time: "now" },
  { from: "Acme Billing", subject: "Your invoice #1042 is ready", time: "2 min" },
  { from: "Acme", subject: "Your sign-in link", time: "5 min" },
];

/** A short horizontal shake on a wrong password, unless the user asked for less motion. */
function shake(element: HTMLElement | null) {
  if (!element || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  element.animate(
    [0, -6, 5, -3, 2, 0].map((x) => ({ transform: `translateX(${x}px)` })),
    { duration: 320, easing: "ease-out" },
  );
}

export function LoginPage() {
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const cardRef = useRef<HTMLElement>(null);
  // The inbox's unread count leaves with it.
  useEffect(() => {
    document.title = "mail-server-dev";
  }, []);

  const onSubmit = async (event: TargetedSubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setPending(true);
    setError(null);
    try {
      const res = await fetch("api/login", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ user: form.get("user"), pass: form.get("pass") }),
      });
      if (res.ok) {
        // Queries that failed with 401 before the login run again.
        await queryClient.invalidateQueries();
        return;
      }
      if (res.status === 401) shake(cardRef.current);
      setError(
        res.status === 401 ? "Wrong username or password." : `Sign-in failed (${res.status}).`,
      );
    } catch {
      setError("The server can't be reached.");
    } finally {
      setPending(false);
    }
  };

  return (
    <div class={loginRoot}>
      <main class={loginMain}>
        <section ref={cardRef} class={loginCard} aria-labelledby="login-title">
          <div class={loginBrand}>
            <Mark />
            <span>
              mail-server<span class={loginSuffix}>-dev</span>
            </span>
          </div>
          <h1 id="login-title" class={loginTitle}>
            Sign in to the inbox
          </h1>
          <p class={loginHint}>
            Use the <code>WEB_USER</code> and <code>WEB_PASS</code> this server was started with.
          </p>
          <form class={loginForm} onSubmit={onSubmit}>
            <label class={loginField}>
              <span class={loginLabel}>Username</span>
              <input class={loginInput} name="user" autocomplete="username" required autoFocus />
            </label>
            <label class={loginField}>
              <span class={loginLabel}>Password</span>
              <input
                class={loginInput}
                name="pass"
                type="password"
                autocomplete="current-password"
                required
              />
            </label>
            {error && (
              <p class={loginError} role="alert">
                {error}
              </p>
            )}
            <button type="submit" class={`${btnPrimary} ${loginSubmit}`} disabled={pending}>
              {pending ? "Signing in…" : "Sign in"}
            </button>
          </form>
        </section>
      </main>
      <aside class={`${stage} ${loginShowcase}`} aria-hidden="true">
        <span class={showcaseKicker}>
          <i class={liveDot} />
          SMTP · catching every mail
        </span>
        <p class={showcaseTitle}>
          What your app sends, <span class={showcaseAccent}>caught before it leaves.</span>
        </p>
        <ul class={showcaseList}>
          {SAMPLE_MAILS.map((mail, index) => (
            <li
              key={mail.subject}
              class={showcaseMail}
              style={{ animationDelay: `${150 + index * 90}ms` }}
            >
              <span class={showcaseAvatar}>{mail.from[0]}</span>
              <span class={showcaseFrom}>{mail.from}</span>
              <span class={showcaseTime}>{mail.time}</span>
              <span class={showcaseSubject}>{mail.subject}</span>
            </li>
          ))}
        </ul>
      </aside>
    </div>
  );
}
