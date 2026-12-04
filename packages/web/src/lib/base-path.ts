// The server sets `<base href="<BASE_PATHNAME>/">` in index.html: "" when served at the root.
export const basePath = (document.querySelector("base")?.getAttribute("href") ?? "/").replace(
  /\/+$/,
  "",
);
