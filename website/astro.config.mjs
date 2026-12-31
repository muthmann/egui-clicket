import { defineConfig } from "astro/config";
import { site } from "./src/site.ts";

const required = [
  "OPERATOR_NAME",
  "OPERATOR_ADDRESS",
  "OPERATOR_EMAIL",
  "TERMS_DATE",
];

// `PUBLISH=1` is for the build that goes online. The legal pages must be complete there.
if (process.env.PUBLISH) {
  const missing = required.filter((name) => !process.env[name]);
  if (missing.length > 0) {
    throw new Error(`Cannot publish without ${missing.join(", ")}. See website/README.md.`);
  }
}

export default defineConfig({
  site: site.url,
  // Otherwise the space at a line break between text and a tag gets lost.
  compressHTML: false,
  trailingSlash: "always",
  devToolbar: { enabled: false },
  markdown: { shikiConfig: { theme: "css-variables" } },
});
