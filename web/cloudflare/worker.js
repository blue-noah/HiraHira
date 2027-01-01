// The Worker of hirahira.keepcalm.fun (ADR 0054): the site's files, and the endpoint of the anonymous
// statistics (ADR 0034). Cloudflare serves the files by itself, without running this code: it runs only
// for /api/* (`runWorkerFirst` in cloudflare.config.ts) and for a path that matches no file.
import { missing } from "./files.js";
import { onRequest } from "./functions/api/stats.js";

export default {
  fetch(request, env) {
    const { pathname } = new URL(request.url);
    return /^\/api\/stats\/?$/.test(pathname) ? onRequest({ request, env }) : missing(request, env);
  },
};
