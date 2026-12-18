import assert from "node:assert/strict";
import test from "node:test";

import { PluginRegistryStore, BUILTIN_PROVIDERS, createRegistryServer } from "./index.ts";

test("PluginRegistryStore validates ids, searches, and filters by category", () => {
  const store = new PluginRegistryStore();
  assert.throws(() =>
    store.upsert({
      manifest: { id: "Bad ID!", name: "Bad", version: "1.0.0", protocol_version: "2.0.0" },
      download_url: "https://example.invalid/bad.zip",
      sha256: "00",
      verified: false,
      categories: [],
    }),
  );

  store.upsert({
    manifest: {
      id: "mcsl.backup-plus",
      name: "Backup Plus",
      version: "1.2.0",
      description: "Incremental backups",
      protocol_version: "2.0.0",
    },
    download_url: "https://example.invalid/backup.zip",
    sha256: "abc",
    verified: true,
    categories: ["backup", "utility"],
  });

  assert.equal(store.list("backup").length, 1);
  assert.equal(store.list(undefined, "utility").length, 1);
  assert.equal(store.list(undefined, "network").length, 0);
  assert.equal(BUILTIN_PROVIDERS.length, 5);
});

test("Registry HTTP server serves /health, /v1/providers, and /v1/plugins", async () => {
  const store = new PluginRegistryStore();
  const server = createRegistryServer(store);
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address();
  assert.ok(addr && typeof addr === "object");

  try {
    const health = await fetch(`http://127.0.0.1:${addr.port}/health`).then((r) => r.json());
    assert.equal(health.status, "ok");

    const providers = await fetch(`http://127.0.0.1:${addr.port}/v1/providers`).then((r) =>
      r.json(),
    );
    assert.equal(providers.providers.length, 5);

    const plugins = await fetch(`http://127.0.0.1:${addr.port}/v1/plugins`).then((r) => r.json());
    assert.deepEqual(plugins.entries, []);
  } finally {
    await new Promise<void>((resolve, reject) =>
      server.close((err) => (err ? reject(err) : resolve())),
    );
  }
});
