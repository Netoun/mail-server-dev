import { defineConfig } from "vite-plus";

// Root Vite+ config: shared lint, fmt and staged settings. packages/web keeps its own
// vite.config.ts for the app build.
export default defineConfig({
  lint: {
    ignorePatterns: ["node_modules/", "dist/", "target/", ".react-email/", "*.lock"],
    plugins: ["typescript", "import", "unicorn", "node"],
    env: { es2022: true, node: true },
    rules: {
      "@typescript-eslint/no-unused-vars": "error",
      "@typescript-eslint/no-explicit-any": "error",
      "no-console": "warn",
      "no-debugger": "error",
    },
    overrides: [
      {
        files: ["packages/web/**", "packages/examples/emails/**"],
        plugins: ["typescript", "import", "unicorn", "react", "node"],
        env: { browser: true, es2022: true },
      },
      {
        files: ["packages/examples/scripts/**"],
        rules: { "no-console": "off" },
      },
    ],
  },
  fmt: {
    ignorePatterns: ["node_modules/", "dist/", "target/", ".react-email/", "*.lock", "bun.lock"],
    printWidth: 100,
    tabWidth: 2,
    singleQuote: false,
    semi: true,
    trailingComma: "all",
    sortPackageJson: true,
  },
  staged: {
    "*.{ts,tsx,js,jsx,mjs,cjs}": "vp check --fix",
  },
});
