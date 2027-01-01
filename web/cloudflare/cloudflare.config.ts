// The Workers of the three sites (ADR 0054), one for each mode: `cf build --mode main`, `amiga` or `msx`.
// The deploy workflow downloads the package the CI built into ./dist, ./dist-amiga or ./dist-msx
// (vite.config.js), and publishes it from here with `cf`.
import { bindings, defineConfig, triggers } from "cf/config";

const SITES: Record<string, { name: string; entrypoint: string; domain: string }> = {
  main: { name: "hirahira", entrypoint: "worker.js", domain: "hirahira.keepcalm.fun" },
  amiga: { name: "hirahira-amiga", entrypoint: "files.js", domain: "amiga.hirahira.keepcalm.fun" },
  msx: { name: "hirahira-msx", entrypoint: "files.js", domain: "msx.hirahira.keepcalm.fun" },
};

export default defineConfig(({ mode }) => {
  const site = SITES[mode ?? ""];
  if (!site) throw new Error(`no site is called "${mode}": use --mode main, amiga or msx`);
  const main = mode === "main";
  return {
    worker: {
      name: site.name,
      entrypoint: site.entrypoint,
      compatibilityDate: "2026-06-01",
      // The main site's domain belongs to its Worker: with it Cloudflare keeps a certificate for
      // hirahira.keepcalm.fun and for the names under it, Amiga and MSX (ADR 0054).
      ...(main && { domains: [site.domain] }),
      // The domain and nothing else. For Amiga and MSX the route is in front of the DNS record that leads
      // to their Pages project.
      triggers: [triggers.fetch({ pattern: `${site.domain}/*`, zone: "keepcalm.fun" })],
      workersDev: false,
      previewUrls: false,
      // No logs: they would hold the address of who calls the endpoint (ADR 0034).
      observability: { enabled: false },
      assets: main ? { runWorkerFirst: ["/api/*"] } : {},
      env: {
        ASSETS: bindings.assets(),
        ...(main && {
          // The anonymous play statistics (functions/api/stats.js). The dataset is created by the first
          // event written to it; its rows are kept for three months.
          STATS: bindings.analyticsEngineDataset({ name: "hirahira_plays" }),
          // The game's page opened, and whether the browser had the WebGPU it needs (ADR 0043).
          OPENINGS: bindings.analyticsEngineDataset({ name: "hirahira_openings" }),
        }),
      },
    },
  };
});
