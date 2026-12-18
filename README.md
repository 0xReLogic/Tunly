# Tunly

[![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=for-the-badge)](https://opensource.org/licenses/MIT)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue?style=for-the-badge)](https://github.com/0xReLogic/Tunly/releases)
[![Download Client](https://img.shields.io/badge/Download-Client-2ea44f?style=for-the-badge&logo=github)](https://github.com/0xReLogic/Tunly/releases)

[![CodeQL](https://github.com/0xReLogic/Tunly/actions/workflows/codeql.yml/badge.svg)](https://github.com/0xReLogic/Tunly/actions/workflows/codeql.yml)
[![Rust CI](https://github.com/0xReLogic/Tunly/actions/workflows/rust-ci.yml/badge.svg)](https://github.com/0xReLogic/Tunly/actions/workflows/rust-ci.yml)
[![Frontend CI](https://github.com/0xReLogic/Tunly/actions/workflows/frontend-ci.yml/badge.svg)](https://github.com/0xReLogic/Tunly/actions/workflows/frontend-ci.yml)
[![Release](https://github.com/0xReLogic/Tunly/actions/workflows/release.yml/badge.svg)](https://github.com/0xReLogic/Tunly/actions/workflows/release.yml)

**Tunly** is a lightweight, open-source HTTP tunnel solution for developers who want full control and instant setup.

No signup. No limits. No tracking. Just you, your app, and a tunnel.
Keep everything on your infrastructure. Full control. No vendor lock-in.

[Download Tunly](https://github.com/0xReLogic/Tunly/releases) · [Quick Start](#self-hosted-setup) · [Report a bug](https://github.com/0xReLogic/Tunly/issues/new)

## Install

Build and install the CLI from crates.io:

```bash
cargo install tunly --locked
```

Or download a prebuilt archive from [Releases](https://github.com/0xReLogic/Tunly/releases).
Every archive includes `tunly`, `tunly-server`, and `tunly-client`.

![Tunly demo: a local app becoming a public URL](docs/tunly-demo.gif)

```bash
# On your VPS
tunly-server --bind 0.0.0.0:8080

# On your laptop
tunly-client --remote-host your-server.com:8080 --local 127.0.0.1:3000
```

Your localhost is now reachable through a shareable Tunly URL.

### macOS

Apple Silicon and Intel Macs can use the same universal download:

```bash
brew install https://github.com/0xReLogic/Tunly/releases/latest/download/tunly.rb
```

Or install manually:

```bash
curl -LO https://github.com/0xReLogic/Tunly/releases/latest/download/tunly-macos-universal.tar.gz
tar xzf tunly-macos-universal.tar.gz
sudo install -m 755 tunly tunly-client tunly-server /usr/local/bin/
```

The universal binary runs natively on both Apple Silicon and Intel Macs.

Check the installation and optionally keep the client connected in the background:

```bash
tunly doctor
tunly install --remote-host tunly.allenarch.dev:8080 --local 127.0.0.1:3000 \
  --token-url https://tunly.allenarch.dev/token
```

Remove the background service with `tunly uninstall`.

### Automatic HTTPS with ACME

Point your domain DNS at the Tunly server, expose port `443`, and let Tunly
obtain and renew a Let's Encrypt certificate automatically:

```bash
tunly-server --bind 0.0.0.0:443 \
  --acme-domain tunly.allenarch.dev \
  --acme-email you@example.com \
  --acme-cache /var/lib/tunly/acme
```

Tunly uses TLS-ALPN validation and persists the ACME account and certificate
cache so renewals do not require a server restart. Use `--acme-staging` while
testing to avoid Let's Encrypt production rate limits.

---

## Why Tunly?

- **Self-hosted**: run the server on your VPS and keep traffic under your control.
- **Simple**: connect a local app and share one URL without creating an account.
- **Secure by default**: ephemeral, single-use tokens are bound to the client IP and session.
- **Fast**: native Rust, WebSockets, HTTP/2, compression, and a small binary footprint.
- **Observable**: built-in dashboard with real-time tunnel monitoring, request logs, and bandwidth tracking. Structured logs and Prometheus metrics included.
- **Cross-platform**: prebuilt binaries and `cargo install` for Linux, macOS, and Windows.

---

## Quick Start

### Docker (Recommended)

Fastest way to deploy Tunly server + dashboard:

```bash
git clone https://github.com/0xReLogic/Tunly
cd Tunly
docker-compose up
```

Then:
- **Server**: http://localhost:8080
- **Dashboard**: http://localhost:3000

The Compose quickstart uses HTTP on port 8080. For direct ACME TLS-ALPN, follow
the binary or systemd setup below. The dashboard shows active tunnels, request
logs, bandwidth usage, and system statistics. Get a token from the dashboard
and start tunneling.

### Self-hosted setup (Binary)

1. **Download** `tunly-client` and `tunly-server` for your OS from [Releases](https://github.com/0xReLogic/Tunly/releases)
2. **Start the server** on your VPS or cloud:
  ```bash
  tunly-server --bind 0.0.0.0:8080
   ```
3. **Run the client** locally:
   ```bash
   tunly-client --remote-host your-server.com:8080
   ```
4. When prompted, get a token from `http://your-server.com:8080/token` and paste it
5. Enter your local address when prompted (default: `127.0.0.1:80`)
6. The client will print your **Public URL**, e.g., `https://your-server.com/s/<session>/` - share this URL
7. View the session log: `https://your-server.com/s/<session>/_log`

> Notes:
> - Long flags use kebab-case (e.g., `--remote-host`, `--token-url`, `--allow-token-query`).
> - Default auth uses header `Authorization: Bearer <token>`. Query `?token=...` works only if server enables `--allow-token-query`.
> - For self-host without TLS, pass `--use-wss=false` so the client uses `ws://` (the flag accepts an explicit boolean, e.g., `--use-wss=false`).

### Deploy Dashboard Separately (Optional)

If you want to run the dashboard without Docker:

1. **Install dependencies**:
   ```bash
   cd frontend
   npm install
   ```

2. **Build the frontend**:
   ```bash
   npm run build
   ```

3. **Set environment variables**:
   ```bash
   export BACKEND_BASE_URL=http://your-server.com:8080
   export TUNLY_INTERNAL_KEY=your-internal-key
   ```

4. **Start the frontend**:
   ```bash
   npm start
   ```

The frontend will be available at `http://localhost:3000` and forward token requests to your Tunly server.

### Build from source

If building from source:

- **Self-host** - run your own server, then point client to it.

  1) Start server (ephemeral token mode):
  ```
  cargo run --bin tunly-server -- --bind 0.0.0.0:9000
  ```

  2a) Start client (interactive, custom server):
  ```
  cargo run --bin tunly-client -- --remote-host <server-ip-or-host>:9000 --use-wss=false --local 127.0.0.1:8080
  ```

  2b) Start client (auto-fetch token):
  ```
  cargo run --bin tunly-client -- --remote-host <server-ip-or-host>:9000 \
    --use-wss=false \
    --local 127.0.0.1:8080 \
    --token-url http://<server-ip-or-host>:9000/token
  ```

  3) Open the Public URL printed by the client, e.g.:
  ```
  http://<server-ip-or-host>:9000/s/<session>/
  ```

  4) Check recent paths accessed by visitors for that session:
  ```
  http://<server-ip-or-host>:9000/s/<session>/_log
  ```

#### Local offline test (no TLS)

For a quick local test without internet:

1) Start server with a fixed token:
```
cargo run --bin tunly-server -- --bind 127.0.0.1:9000 --token devtoken
```

2) Start client (interactive) and connect over ws:
```
cargo run --bin tunly-client -- --remote-host 127.0.0.1:9000 --use-wss=false
```
When prompted, enter `devtoken`, then your local app address (e.g., `127.0.0.1:8080`).

### Loginless / Ephemeral Token Mode (no dashboard, no signup)

If you don't want to manage a static token, run the server without `--token` and without env `TUNLY_TOKEN`. The server will issue one-time tokens bound to the requester's IP via `/token`.

- **Start server (ephemeral mode)**
  ```
  tunly-server.exe --port 9000
  ```
- **Client auto-fetch token (advanced)**
  ```
  tunly-client.exe --remote-host <vps-address>:9000 --token-url http://<vps-address>:9000/token
  ```
  The client fetches a token from `/token` (JSON or plain text) and connects via WebSocket using that token.

Notes:
- Tokens are one-time use, may be bound to the requester IP, and expire in ~5 minutes.
- Default auth is via header `Authorization: Bearer <token>`; `?token=` query is disabled unless `--allow-token-query` is set on the server.
- If you prefer a fixed token, set `--token <value>` or env `TUNLY_TOKEN` on the server and keep using `config.txt` or env on the client.

### Fixed vs Ephemeral Tokens

- **Fixed Token**
  - Server: run with `--token <value>` or env `TUNLY_TOKEN`.
  - Client: paste token when prompted, or set it via `config.txt`/`TUNLY_TOKEN`.
  - Best for interactive UX testing and simple setups.

- **Ephemeral Token**
  - Server: run without `--token` (issues one-time tokens via `/token`, tied to `session`+IP, TTL ~5 minutes).
  - Client: use `--token-url http://<server>:<port>/token` so the token matches the current `sid` automatically.
  - Manual prompt is not compatible with Ephemeral mode (will be rejected as invalid).

### Server Hosting Options
- **Cheap VPS**: DigitalOcean, Vultr, Linode ($5/month)
- **Free cloud**: Oracle Cloud Free Tier, Google Cloud Free Tier
- **Platform-as-a-Service**: Render, Railway, Koyeb (easy deployment)

---

## Dashboard & Monitoring

Tunly includes a built-in web dashboard for monitoring active tunnels and requests in real-time.

### Accessing the Dashboard

When running with the frontend (Docker Compose):
- **Dashboard**: http://localhost:3000/dashboard

When running server-only, use the API directly:
- **Active tunnels**: `GET http://localhost:8080/api/tunnels`
- **Server stats**: `GET http://localhost:8080/api/stats`
- **Request history**: `GET http://localhost:8080/api/requests`

### Dashboard Features

- **Tunnels View**: Monitor all active tunnels with session ID, request count, status, creation time, and last activity
- **Requests Log**: Real-time request history showing method, URI, HTTP status, and latency
- **Statistics**: Active tunnel count, total requests, uptime, and server status
- **Health & Metrics**: Inspect server/tunnel health, uptime, latency, error rate, request activity, and traffic volume
- **Managed Tokens**: Create, list, rotate, and revoke scoped tokens from the dashboard
- **Settings**: View server configuration and system information, including the running version

### API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/tunnels` | GET | List active tunnels with metadata |
| `/api/tunnels/{session_id}/health` | GET | Tunnel connection state, last activity, uptime, and 5xx error rate among the last 50 logged requests |
| `/api/stats` | GET | Server statistics (active sessions, total requests, uptime) |
| `/api/requests` | GET | Recent request history (last 50 requests) |
| `/health` | GET | Server health and uptime |
| `/ready` | GET | Server readiness |
| `/healthz` | GET | Plain-text health check for existing deployments |
| `/metrics` | GET | Prometheus metrics |

Dashboard API endpoints return JSON and auto-refresh every 5 seconds. The health and metrics view uses the Prometheus counters exposed at `/metrics`.

### Managed tokens

Set `TUNLY_ADMIN_KEY` to enable the token-management API. Send it in the `X-Admin-Key` header over HTTPS:

In the dashboard, open **Managed Tokens** and enter this key to manage tokens. The key is kept only in the page's memory and is cleared on refresh; serve the dashboard over HTTPS when managing production tokens.

```bash
curl -H "X-Admin-Key: $TUNLY_ADMIN_KEY" https://your-server/admin/tokens
curl -X POST https://your-server/admin/tokens \
  -H "X-Admin-Key: $TUNLY_ADMIN_KEY" \
  -H "Content-Type: application/json" \
  -d '{"created_by":"operator","expires_in_secs":2592000,"permissions":["tunnel:connect","tunnel:proxy"]}'
```

The create and rotate responses return the secret once; only its SHA-256 hash is stored. The list API returns metadata, never token secrets. `tunnel:connect` allows a WebSocket connection, while `tunnel:proxy` allows that connection to proxy HTTP requests. Omit `expires_in_secs` for a non-expiring token. Token metadata and revocations persist in `tokens.sqlite3` under `TUNLY_DATA_DIR` (default: `./.tunly`).

- `GET /admin/tokens` - list token metadata
- `POST /admin/tokens` - create a token (`created_by`, optional `expires_in_secs`, and `permissions`)
- `POST /admin/tokens/revoke` - revoke by `{"id":"tok_..."}`
- `POST /admin/tokens/rotate` - revoke and replace by `{"id":"tok_..."}`

`TUNLY_ADMIN_KEY` is separate from `TUNLY_INTERNAL_KEY`, which only protects ephemeral `/token` issuance. Admin routes return `503` when token management is not configured.

### Prometheus metrics and logs

`GET /metrics` exports tunnel/connection totals, active connections, request totals and errors, latency, traffic bytes, reconnects, authentication failures, and rate-limit counters. Server and client logs are JSON lines and respect `RUST_LOG` (defaults to `info`). Request paths, query strings, session IDs, and token values are excluded from proxy log events.

The dashboard lock-path microbenchmark compares the previous blocking lock access with the async snapshot implementation:

```bash
cargo run --manifest-path backend/Cargo.toml --release --example performance_benchmark
```

The backend integration suite also includes a concurrent proxy test.

---

## Environment & Deploy

You can configure Tunly using environment variables. See the `.env.example` files in the root, `backend/`, and `frontend/` directories for templates.

- **Server env**:
  - `PORT` (from platform, e.g., Render, Koyeb) - server listens on this port automatically.
  - `TUNLY_TOKEN` - optional; if set, server uses fixed-token mode. If not set and `--token` is not provided, server uses ephemeral mode with `/token` issuance.
  - `TUNLY_INTERNAL_KEY` - optional; if set, restricts `/token` access to requests providing this key in the `X-Internal-Key` header (prevents direct `curl` requests to your backend).
  - `TUNLY_ADMIN_KEY` - optional high-entropy secret that enables `/admin/tokens`.
  - `TUNLY_DATA_DIR` - persistent data directory for managed token metadata (default: `./.tunly`).
  - `TUNLY_ACME_DOMAINS`, `TUNLY_ACME_EMAILS`, `TUNLY_ACME_CACHE` - optional automatic TLS configuration.
- **Client config**:
  - `config.txt` with `token: <value>` (tolerant to `token=`/`token:`/`tokenn`).
  - Or env `TUNLY_TOKEN`.
  - Or runtime fetch via `--token-url http://<server>:<port>/token` (ephemeral mode).
- **Frontend env**:
  - `BACKEND_BASE_URL` - base URL of your Tunly backend (e.g., `https://<your-app>.koyeb.app` or your custom domain). Used by the Next.js proxy route `app/api/token/route.ts` to call `/token`.
  - `TUNLY_INTERNAL_KEY` - must match the server's key to allow the frontend to fetch tokens securely via the Next.js API route.
- **Deploy on Koyeb**:
  - Source: Docker → Dockerfile path: `backend/Dockerfile`
  - Health check: `GET /healthz`
  - Environment:
    - `TUNLY_TOKEN` (optional): set for Fixed mode; leave empty for Ephemeral mode (`/token` enabled)
    - `PORT`: injected automatically by Koyeb (no need to set)
  - Optional: add a custom domain; Koyeb will provision TLS automatically
- **Deploy with systemd**:
  - Install the server binary as `/usr/local/bin/tunly-server`.
  - Install `deploy/systemd/tunly-server.service` into `/etc/systemd/system/`.
  - Copy `deploy/examples/tunly-server.env.example` to `/etc/tunly/tunly-server.env`, set a unique `TUNLY_ADMIN_KEY` if token management is needed, and restrict the file to root (`chmod 0600`).
  - For direct ACME TLS-ALPN, set `PORT=443`, configure the ACME domain/email, and allow inbound port 443. The unit grants only `CAP_NET_BIND_SERVICE` for this low-port bind.
  - Run `systemctl daemon-reload && systemctl enable --now tunly-server`.
  - The unit runs as an unprivileged dynamic user and persists token data and ACME state under `/var/lib/tunly`.

---

## Security & Limits

- `/token` rate limit: 10 requests per 60 seconds per IP
- Ephemeral token TTL: ~5 minutes; single use; bound to requester's IP and session id
- Proxy request body limit: 2 MB
- Session idle TTL: ~10 minutes (inactive sessions are garbage-collected)

---

## Logs & Observability

- Server and client emit JSON logs with timestamp, severity, event, and relevant request status/latency fields.
- Proxy logs omit request URLs, query strings, session IDs, and authentication secrets.
- **Session log page** lists the last ~50 requests for a session:
  - URL: `http://<server>/s/<session>/_log`
  - Shows: Method, URI, Status, Duration (ms)
  - Includes quick links to `/, /api, /blog` for quick checks

## API Endpoints

- `GET /healthz` - health check
- `GET /token` - issue ephemeral token (available only in Ephemeral mode)
- `GET /ws?sid=<session>` - WebSocket entrypoint (use `Authorization: Bearer <token>` header)
- `GET /s/:sid/_log` - recent paths accessed for the session
- `ANY /s/:sid/<...>` - proxied traffic routed to the connected client

## Troubleshooting

- **“Token is invalid or has expired.”**
  - Cause: Server is in Ephemeral mode but client used manual token prompt (token doesn’t match `sid`).
  - Fix: Use `--token-url http://<server>:<port>/token`, or run server with a fixed token (`--token <value>`) and then use manual prompt.

- **Cannot connect over wss on localhost/self-host**
  - Cause: No TLS certificate for your self-hosted server.
  - Fix: Add `--use-wss=false` to use plain `ws://` during local testing.

## Security

- Token is the "password" for your tunnel.
- Don't share tokens with untrusted people.
- Change tokens regularly for extra security.

---

## License

MIT License - free to use for commercial and non-commercial purposes.
 
