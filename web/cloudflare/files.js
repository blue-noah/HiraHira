// The Worker of the Amiga and MSX sites (ADR 0054), and what the main site's does with a path it does
// not know. Cloudflare serves the files by itself, without running this code: it runs only for a path
// that matches no file.
//
// Cloudflare can answer with 404.html by itself too (`not_found_handling`), but it gives that answer
// the headers of the path: a file of /v/ asked for while a new version is being published would be
// "not found" for a year in that browser. Here the answer is never kept.

export async function missing(request, env) {
  const page = await env.ASSETS.fetch(new URL("/404", request.url));
  const headers = new Headers(page.headers);
  headers.set("Cache-Control", "no-store");
  headers.delete("ETag");
  return new Response(request.method === "HEAD" ? null : page.body, { status: 404, headers });
}

export default { fetch: missing };
