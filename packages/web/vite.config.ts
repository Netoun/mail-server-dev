import { defineConfig } from "vite-plus";
import preact from "@preact/preset-vite";
import { vanillaExtractPlugin } from "@vanilla-extract/vite-plugin";

// https://vitejs.dev/config/
export default defineConfig({
  plugins: [vanillaExtractPlugin(), preact()],
  // Inline react-query so the preact preset's react -> preact/compat alias applies in tests.
  test: { server: { deps: { inline: [/@tanstack/] } } },
  server: {
    proxy: {
      "/api": {
        target: "http://localhost:1080/api",
        changeOrigin: true,
        rewrite: (path) => path.replace(/^\/api/, ""),
      },
    },
  },
});
