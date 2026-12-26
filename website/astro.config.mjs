import { existsSync } from "node:fs";
import { defineConfig } from "astro/config";

const required = [
  "SITE_URL",
  "APP_URL",
  "OPERATOR_NAME",
  "OPERATOR_ADDRESS",
  "OPERATOR_EMAIL",
  "WEBSITE_HOST",
  "INBOX_HOSTS",
];

// `PUBLISH=1` is for the build that goes online. The legal pages must be complete there.
if (process.env.PUBLISH) {
  const missing = required.filter((name) => !process.env[name]);
  if (missing.length > 0) {
    throw new Error(`Cannot publish without ${missing.join(", ")}. See website/README.md.`);
  }
  if (!existsSync("src/pages/terms.astro")) {
    throw new Error("Cannot publish without the terms of service in src/pages/terms.astro.");
  }
}

export default defineConfig({
  site: process.env.SITE_URL,
  // Otherwise the space at a line break between text and a tag gets lost.
  compressHTML: false,
  trailingSlash: "always",
  devToolbar: { enabled: false },
  markdown: { shikiConfig: { theme: "css-variables" } },
});
