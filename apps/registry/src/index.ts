import http from "node:http";

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  description?: string;
  authors?: string[];
  protocol_version: string;
  permissions?: string[];
  hooks?: string[];
  frontend_entry?: string | null;
}

export interface RegistryEntry {
  manifest: PluginManifest;
  download_url: string;
  sha256: string;
  verified: boolean;
  categories: string[];
}

export interface DeclarativeProviderSummary {
  id: string;
  display_name: string;
  kind: "download_source" | "instance_template" | "runtime_detector" | "extension_widget";
  description: string;
}

export const BUILTIN_PROVIDERS: DeclarativeProviderSummary[] = [
  {
    id: "fastmirror",
    display_name: "FastMirror",
    kind: "download_source",
    description: "FastMirror Minecraft core mirror",
  },
  {
    id: "mcslsync",
    display_name: "MCSLSync",
    kind: "download_source",
    description: "MCSLSync official core index",
  },
  {
    id: "mslapi",
    display_name: "MSLAPI",
    kind: "download_source",
    description: "MSL API download source",
  },
  {
    id: "polarsmirror",
    display_name: "PolarsMirror",
    kind: "download_source",
    description: "PolarsMirror core mirror",
  },
  {
    id: "rainyun",
    display_name: "RainYun",
    kind: "download_source",
    description: "RainYun mirror download source",
  },
];

export class PluginRegistryStore {
  private entries = new Map<string, RegistryEntry>();

  upsert(entry: RegistryEntry): RegistryEntry {
    if (!entry.manifest.id || !/^[a-z0-9._-]+$/.test(entry.manifest.id)) {
      throw new Error("Invalid plugin manifest id");
    }
    this.entries.set(entry.manifest.id, entry);
    return entry;
  }

  list(query?: string, category?: string): RegistryEntry[] {
    const q = query?.trim().toLowerCase() ?? "";
    const cat = category?.trim().toLowerCase() ?? "";
    return Array.from(this.entries.values())
      .filter((entry) => {
        if (cat && !entry.categories.some((c) => c.toLowerCase() === cat)) return false;
        if (!q) return true;
        return (
          entry.manifest.id.toLowerCase().includes(q) ||
          entry.manifest.name.toLowerCase().includes(q) ||
          (entry.manifest.description ?? "").toLowerCase().includes(q)
        );
      })
      .sort((a, b) => a.manifest.id.localeCompare(b.manifest.id));
  }

  get(id: string): RegistryEntry | undefined {
    return this.entries.get(id);
  }
}

function sendJson(res: http.ServerResponse, status: number, payload: unknown) {
  res.writeHead(status, { "content-type": "application/json; charset=utf-8" });
  res.end(JSON.stringify(payload));
}

export function createRegistryServer(store = new PluginRegistryStore()) {
  return http.createServer((req, res) => {
    const url = new URL(req.url ?? "/", "http://127.0.0.1");

    if (req.method === "GET" && url.pathname === "/health") {
      return sendJson(res, 200, { status: "ok", service: "mcsl-registry" });
    }

    if (req.method === "GET" && url.pathname === "/v1/providers") {
      return sendJson(res, 200, { providers: BUILTIN_PROVIDERS });
    }

    if (req.method === "GET" && url.pathname === "/v1/plugins") {
      const q = url.searchParams.get("q") ?? undefined;
      const category = url.searchParams.get("category") ?? undefined;
      return sendJson(res, 200, { entries: store.list(q, category) });
    }

    if (req.method === "GET" && url.pathname.startsWith("/v1/plugins/")) {
      const id = decodeURIComponent(url.pathname.slice("/v1/plugins/".length));
      const found = store.get(id);
      if (!found) return sendJson(res, 404, { error: "plugin not found" });
      return sendJson(res, 200, { entry: found });
    }

    return sendJson(res, 404, { error: "not found" });
  });
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const port = Number(process.env.PORT ?? 11460);
  const host = process.env.HOST ?? "127.0.0.1";
  const server = createRegistryServer();
  server.listen(port, host, () => {
    console.log(`mcsl-registry listening on http://${host}:${port}`);
  });
}
