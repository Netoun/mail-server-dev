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
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { themeClass } from "./lib/theme.css";

import { MailDetails } from "./features/mails/pages/mails-details";
import { useEffect } from "preact/hooks";
import { basePath } from "./lib/base-path";
import { useThemeStore } from "./lib/theme-store";

const queryClient = new QueryClient();

function ThemeEffect() {
  const { resolvedTheme } = useThemeStore();
  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove("light", "dark");
    root.classList.add(themeClass, resolvedTheme);
  }, [resolvedTheme]);
  return null;
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeEffect />
      <LocationProvider>
        <Container>
          <Router>
            <Route path={`${basePath}/`} component={Home} />
            <Route path={`${basePath}/mail/:id`} component={MailDetails} />
            <Route default component={NotFound} />
          </Router>
        </Container>
      </LocationProvider>
    </QueryClientProvider>
  );
}

const root = document.getElementById("app");
if (root) render(<App />, root);
