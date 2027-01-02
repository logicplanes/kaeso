// Kaeso on Railway: a public edge, a private gateway and console, Railway Postgres and Redis.
// Docs: https://docs.kaeso.app/self-hosting/platforms/railway
import { defineRailway, image, postgres, project, redis, service } from "railway/iac";

const GATEWAY_IMAGE = "ghcr.io/logicplanes/kaeso-gateway:0.12.10";
const CONSOLE_IMAGE = "ghcr.io/logicplanes/kaeso-console:0.12.10";

// Railway's private network is IPv6, and also IPv4 (10.x) in environments created after October 2025,
// so the gateway listens on every address family and trusts the edge from the private ranges.
// Railway's health checks call the port in PORT, so every service sets it to the port it listens on.
const TRUSTED_PROXIES = "fc00::/7,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,127.0.0.0/8,::1/128";

export default defineRailway((ctx) => {
  const db = postgres("kaeso-postgres");
  const cache = redis("kaeso-valkey");

  const gateway = service("kaeso-gateway", {
    source: image(GATEWAY_IMAGE, { autoUpdates: { type: "disabled" } }),
    healthcheck: "/healthz",
    healthcheckTimeout: 300,
    env: {
      PORT: "8080",
      KAESO_LISTEN: "[::]:8080",
      KAESO_METRICS_LISTEN: "127.0.0.1:9100",
      KAESO_PUBLIC_URL: ctx.shared.KAESO_PUBLIC_URL,
      KAESO_MASTER_KEYS: ctx.shared.KAESO_MASTER_KEYS,
      KAESO_SETUP_EMAIL: ctx.shared.KAESO_SETUP_EMAIL,
      KAESO_CLICKHOUSE_URL: ctx.shared.KAESO_CLICKHOUSE_URL,
      KAESO_SMTP_HOST: ctx.shared.KAESO_SMTP_HOST,
      KAESO_SMTP_PORT: ctx.shared.KAESO_SMTP_PORT,
      KAESO_SMTP_USER: ctx.shared.KAESO_SMTP_USER,
      KAESO_SMTP_PASSWORD: ctx.shared.KAESO_SMTP_PASSWORD,
      KAESO_SMTP_FROM: ctx.shared.KAESO_SMTP_FROM,
      KAESO_POSTGRES_URL: db.env.DATABASE_URL,
      KAESO_VALKEY_URL: cache.env.REDIS_URL,
      KAESO_TRUSTED_PROXIES: TRUSTED_PROXIES,
      KAESO_SEARCH_ENGINES: "false",
      KAESO_LOG_FORMAT: "json",
      // A service's file system goes with each deploy, so usage has no spool to wait in.
      KAESO_USAGE_SPOOL_DIR: "off",
      // KAESO_SHUTDOWN_GRACE (30s), then up to 10s each to record outcomes, write usage and logs, and send mail.
      // Railway kills a replaced service at once unless told.
      RAILWAY_DEPLOYMENT_DRAINING_SECONDS: "75",
    },
  });

  const console = service("kaeso-console", {
    source: image(CONSOLE_IMAGE, { autoUpdates: { type: "disabled" } }),
    healthcheck: "/healthz",
    // Set once, on the gateway.
    env: { PORT: "3000", KAESO_SEARCH_ENGINES: "${{kaeso-gateway.KAESO_SEARCH_ENGINES}}" },
  });

  const edge = service("kaeso-edge", {
    source: image(CONSOLE_IMAGE, { autoUpdates: { type: "disabled" } }),
    start: "kaeso-edge",
    healthcheck: "/kaeso-edge/healthz",
    // Railway's proxy currently connects from the shared address space, a range Railway doesn't promise,
    // and overwrites X-Real-IP with the caller's address.
    env: {
      PORT: "8080",
      KAESO_EDGE_TRUSTED_PROXIES: "100.64.0.0/10",
      KAESO_EDGE_CLIENT_IP_HEADERS: "X-Real-IP",
      KAESO_GATEWAY_UPSTREAM: "${{kaeso-gateway.RAILWAY_PRIVATE_DOMAIN}}:8080",
      KAESO_CONSOLE_UPSTREAM: "${{kaeso-console.RAILWAY_PRIVATE_DOMAIN}}:3000",
      // Streams that run through a replaced edge get as long to finish as the gateway gives them.
      RAILWAY_DEPLOYMENT_DRAINING_SECONDS: "30",
    },
  });

  return project("kaeso", {
    resources: [db, cache, gateway, console, edge],
  });
});
