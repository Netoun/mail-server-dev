import { render } from "preact";
import { LocationProvider, Router, Route } from "preact-iso";

import { Home } from "./features/home/pages/home-page";
import { NotFound } from "./features/errors/404-page";
// Fonts are bundled, not fetched from a CDN: the inbox runs offline. They are imported here,
// not from a *.css.ts file, whose side-effect imports vanilla-extract drops at build time.
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./style.css";
import { Container } from "./features/layouts/container";
import { QueryClientProvider } from "@tanstack/react-query";
import { themeClass } from "./lib/theme.css";

import { MailDetails } from "./features/mails/pages/mails-details";
import { useEffect } from "preact/hooks";
import { basePath } from "./lib/base-path";
import { useThemeStore } from "./lib/theme-store";
import { queryClient, useAuth } from "./lib/api";
import { LoginPage } from "./features/auth/login-page";
import type { ComponentChildren } from "preact";

function ThemeEffect() {
  const { resolvedTheme } = useThemeStore();
  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove("light", "dark");
    root.classList.add(themeClass, resolvedTheme);
  }, [resolvedTheme]);
  return null;
}

/** Shows the login page instead of the inbox while a session login is missing. The inbox stays
 * unmounted until then: its header, list and event stream all need the session. */
function AuthGate({ children }: { children: ComponentChildren }) {
  const { data, isError } = useAuth();
  if (isError) return <>{children}</>;
  if (!data) return null;
  if (data.mode === "session" && !data.authenticated) return <LoginPage />;
  return <>{children}</>;
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeEffect />
      <LocationProvider>
        <AuthGate>
          <Container>
            <Router>
              <Route path={`${basePath}/`} component={Home} />
              <Route path={`${basePath}/mail/:id`} component={MailDetails} />
              <Route default component={NotFound} />
            </Router>
          </Container>
        </AuthGate>
      </LocationProvider>
    </QueryClientProvider>
  );
}

const root = document.getElementById("app");
if (root) render(<App />, root);
