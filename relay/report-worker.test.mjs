import test from "node:test";
import assert from "node:assert/strict";
import worker from "./report-worker.js";

function req(body, headers = {}, method = "POST") {
  const init = { method, headers: { "content-type": "application/json", ...headers } };
  if (method !== "GET" && method !== "HEAD") {
    init.body = typeof body === "string" ? body : JSON.stringify(body);
  }
  return new Request("https://relay.test/report", init);
}

test("creates a labeled GitHub issue", async () => {
  let sent;
  globalThis.fetch = async (url, init) => {
    sent = { url, init };
    return Response.json({ html_url: "https://github.com/mytab0r/basalt-manager/issues/1" });
  };
  const res = await worker.fetch(
    req({ title: "T", body: "B", app_version: "0.2.9" }, { "x-report-key": "k" }),
    { GITHUB_TOKEN: "t", REPORT_KEY: "k" },
  );
  assert.equal(res.status, 200);
  assert.deepEqual(await res.json(), { issue_url: "https://github.com/mytab0r/basalt-manager/issues/1" });
  assert.equal(sent.url, "https://api.github.com/repos/mytab0r/basalt-manager/issues");
  const payload = JSON.parse(sent.init.body);
  assert.deepEqual(payload.labels, ["bug"]);
  assert.equal(payload.title, "T");
});

test("rejects missing key, oversized body and bad method", async () => {
  const env = { GITHUB_TOKEN: "t", REPORT_KEY: "k" };
  assert.equal((await worker.fetch(req({ title: "T", body: "B" }), env)).status, 401);
  const big = "x".repeat(600_001);
  assert.equal((await worker.fetch(req({ title: "T", body: big }, { "x-report-key": "k" }), env)).status, 413);
  assert.equal((await worker.fetch(req("", { "x-report-key": "k" }, "GET"), env)).status, 405);
});

test("returns 502 when GitHub rejects", async () => {
  globalThis.fetch = async () => new Response("no", { status: 403 });
  const res = await worker.fetch(
    req({ title: "T", body: "B" }, { "x-report-key": "k" }),
    { GITHUB_TOKEN: "t", REPORT_KEY: "k" },
  );
  assert.equal(res.status, 502);
});
