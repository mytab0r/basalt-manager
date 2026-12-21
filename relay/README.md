# Basalt report relay

Cloudflare Worker that accepts a redacted report from the app and creates an
issue in `mytab0r/basalt-manager`. The GitHub token lives only in the Worker.

Deploy:

```sh
cd relay
npx wrangler deploy
npx wrangler secret put GITHUB_TOKEN   # fine-grained token: Issues read/write on mytab0r/basalt-manager
npx wrangler secret put REPORT_KEY     # random string; embedded in the app as a build-time public key
```

Build the app with the Worker URL and key:

```sh
BASALT_REPORT_URL=https://basalt-report-relay.<subdomain>.workers.dev/report \
BASALT_REPORT_KEY=<same key> npm run tauri build
```

Without these build-time variables the app skips the relay and falls back to
local `gh`/token credentials, then to local JSON plus browser for manual reports.
