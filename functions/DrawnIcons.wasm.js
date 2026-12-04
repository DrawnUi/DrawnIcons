// The wasm is the bulk of the page. Cloudflare Pages compresses it on the fly at a fast brotli level
// (2.7 MB); the build also writes DrawnIcons.wasm.br at the highest level (2.0 MB), and this sends
// that one to every browser that takes brotli (all current ones). Others get the plain file.
export async function onRequest({ request, env }) {
  if (request.method !== "GET" && request.method !== "HEAD") {
    return env.ASSETS.fetch(request);
  }
  if (!(request.headers.get("Accept-Encoding") || "").includes("br")) {
    return env.ASSETS.fetch(request);
  }
  const packed = await env.ASSETS.fetch(new URL("/DrawnIcons.wasm.br", request.url));
  if (!packed.ok) {
    return env.ASSETS.fetch(request);
  }
  return new Response(request.method === "HEAD" ? null : packed.body, {
    headers: {
      "Content-Type": "application/wasm",
      "Content-Encoding": "br",
      "Cache-Control": "public, max-age=31536000, immutable",
      Vary: "Accept-Encoding",
    },
    encodeBody: "manual",
  });
}
