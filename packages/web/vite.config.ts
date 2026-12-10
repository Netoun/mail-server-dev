import { defineConfig } from "vite-plus";
import preact from "@preact/preset-vite";
import { vanillaExtractPlugin } from "@vanilla-extract/vite-plugin";

// https://vitejs.dev/config/
export default defineConfig({
  // Relative asset URLs follow the `<base href>` the server sets for BASE_PATHNAME.
  base: "./",
  plugins: [vanillaExtractPlugin(), preact()],
  // Inline react-query and zustand so the preact preset's react -> preact/compat alias applies in tests.
  test: {
    server: { deps: { inline: [/@tanstack/, /zustand/] } },
    setupFiles: ["./src/test-setup.ts"],
  },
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
