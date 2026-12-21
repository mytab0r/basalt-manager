// Cloudflare Worker: receives a redacted bug report without any client credentials
// and creates a GitHub issue using the server-side GITHUB_TOKEN secret.
const MAX_BYTES = 600_000;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname !== "/report") return new Response("not found", { status: 404 });
    if (request.method !== "POST") return new Response("method not allowed", { status: 405 });
    if (env.REPORT_KEY && request.headers.get("x-report-key") !== env.REPORT_KEY) {
      return new Response("unauthorized", { status: 401 });
    }
    const text = await request.text();
    if (new TextEncoder().encode(text).length > MAX_BYTES) {
      return new Response("payload too large", { status: 413 });
    }
    let data;
    try { data = JSON.parse(text); } catch { return new Response("bad json", { status: 400 }); }
    const title = typeof data?.title === "string" ? data.title.trim().slice(0, 200) : "";
    const body = typeof data?.body === "string" ? data.body.slice(0, 60_000) : "";
    if (!title || !body) return new Response("title and body required", { status: 400 });
    if (!env.GITHUB_TOKEN) return new Response("relay not configured", { status: 500 });
    const resp = await fetch("https://api.github.com/repos/mytab0r/basalt-manager/issues", {
      method: "POST",
      headers: {
        Authorization: `Bearer ${env.GITHUB_TOKEN}`,
        Accept: "application/vnd.github+json",
        "User-Agent": `basalt-report-relay/${data.app_version || "unknown"}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ title, body, labels: ["bug"] }),
    });
    if (!resp.ok) return new Response("github error", { status: 502 });
    const issue = await resp.json();
    return Response.json({ issue_url: issue.html_url });
  },
};
