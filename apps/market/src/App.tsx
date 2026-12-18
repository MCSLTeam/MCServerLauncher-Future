import { useEffect, useState } from "react";
import { RefreshCw, ShieldCheck } from "lucide-react";

import { Badge, Button, Card, EmptyState, Input, Label } from "@mcslteam/mcsl-ui-kit";

interface RegistryEntry {
  manifest: {
    id: string;
    name: string;
    version: string;
    description?: string;
    protocol_version: string;
  };
  verified: boolean;
  categories: string[];
}

export function App() {
  const [registryUrl, setRegistryUrl] = useState("http://127.0.0.1:11460");
  const [query, setQuery] = useState("");
  const [entries, setEntries] = useState<RegistryEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function loadCatalog() {
    setLoading(true);
    setError(null);
    try {
      const url = new URL("/v1/plugins", registryUrl);
      if (query.trim()) url.searchParams.set("q", query.trim());
      const res = await fetch(url.toString());
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = (await res.json()) as { entries: RegistryEntry[] };
      setEntries(data.entries ?? []);
    } catch (err) {
      setEntries([]);
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void loadCatalog();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <main className="mx-auto max-w-5xl space-y-6 p-6 md:p-10">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">MCSL Plugin Market</h1>
          <p className="text-sm text-[var(--muted)]">
            Browse verified extensions from a connected mcsl-registry index.
          </p>
        </div>
        <Button size="sm" variant="primary" disabled={loading} onClick={() => void loadCatalog()}>
          <RefreshCw className="h-3.5 w-3.5" />
          Refresh
        </Button>
      </div>

      <Card className="grid grid-cols-1 gap-4 p-5 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label className="text-xs font-medium">Registry URL</Label>
          <Input value={registryUrl} onChange={(e) => setRegistryUrl(e.target.value)} />
        </div>
        <div className="space-y-1.5">
          <Label className="text-xs font-medium">Search</Label>
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by plugin name or id..."
          />
        </div>
      </Card>

      {error && <p className="text-sm text-rose-500">Registry error: {error}</p>}

      {entries.length === 0 ? (
        <Card>
          <EmptyState message="No plugins found in the connected registry index." />
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {entries.map((entry) => (
            <Card key={entry.manifest.id} className="space-y-3 p-5">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <div className="text-base font-semibold">{entry.manifest.name}</div>
                  <div className="font-mono text-xs text-[var(--muted)]">{entry.manifest.id}</div>
                </div>
                {entry.verified && (
                  <Badge tone="success">
                    <ShieldCheck className="h-3 w-3" />
                    Verified
                  </Badge>
                )}
              </div>
              {entry.manifest.description && (
                <p className="text-sm text-[var(--muted)]">{entry.manifest.description}</p>
              )}
              <div className="flex flex-wrap gap-1.5">
                <Badge tone="neutral">v{entry.manifest.version}</Badge>
                {entry.categories.map((cat) => (
                  <Badge key={cat} tone="primary">
                    {cat}
                  </Badge>
                ))}
              </div>
            </Card>
          ))}
        </div>
      )}
    </main>
  );
}
