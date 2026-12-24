// @ts-check
import { defineConfig } from "astro/config";
import { site } from "./src/site.config.ts";

export default defineConfig({
  site: site.url ?? undefined,
  build: { inlineStylesheets: "always" },
  devToolbar: { enabled: false },
});
