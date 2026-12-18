import { useMemo, useState } from "react";
import { Check, Copy } from "lucide-react";

import { PROTOCOL_VERSION } from "@mcslteam/mcsl-protocol-ts";
import { Badge, Button, Card, Input, Label, TextArea } from "@mcslteam/mcsl-ui-kit";

export function App() {
  const [id, setId] = useState("mcsl.example-plugin");
  const [name, setName] = useState("Example Plugin");
  const [version, setVersion] = useState("1.0.0");
  const [description, setDescription] = useState("Out-of-process plugin for MCSL Future.");
  const [hooks, setHooks] = useState("instance.started,instance.stopped");
  const [permissions, setPermissions] = useState("instance.read");
  const [copied, setCopied] = useState(false);

  const idValid = /^[a-z0-9._-]+$/.test(id) && id.length > 0;
  const manifest = useMemo(
    () => ({
      id,
      name,
      version,
      description,
      protocol_version: PROTOCOL_VERSION,
      permissions: permissions
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      hooks: hooks
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
    }),
    [id, name, version, description, permissions, hooks],
  );

  const jsonOutput = JSON.stringify(manifest, null, 2);

  async function handleCopy() {
    await navigator.clipboard.writeText(jsonOutput);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  }

  return (
    <main className="mx-auto max-w-5xl space-y-6 p-6 md:p-10">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">MCSL Plugin Designer</h1>
          <p className="text-sm text-[var(--muted)]">
            Generate validated out-of-process plugin manifests (MFP v{PROTOCOL_VERSION}).
          </p>
        </div>
        <Badge tone={idValid ? "success" : "danger"}>{idValid ? "Valid Manifest" : "Invalid ID"}</Badge>
      </div>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <Card className="space-y-4 p-6">
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">Plugin ID</Label>
            <Input value={id} onChange={(e) => setId(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">Display Name</Label>
            <Input value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">Version</Label>
            <Input value={version} onChange={(e) => setVersion(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">Description</Label>
            <TextArea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              rows={3}
              fullWidth
            />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">Permissions (comma-separated)</Label>
            <Input value={permissions} onChange={(e) => setPermissions(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label className="text-xs font-medium">Hooks (comma-separated)</Label>
            <Input value={hooks} onChange={(e) => setHooks(e.target.value)} />
          </div>
        </Card>

        <Card className="space-y-3 p-6">
          <div className="flex items-center justify-between">
            <span className="text-sm font-semibold">plugin.manifest.json</span>
            <Button size="sm" variant="primary" onClick={() => void handleCopy()}>
              {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              {copied ? "Copied" : "Copy JSON"}
            </Button>
          </div>
          <pre className="overflow-x-auto rounded-lg border border-[var(--border)] bg-[var(--background)] p-4 font-mono text-xs">
            {jsonOutput}
          </pre>
        </Card>
      </div>
    </main>
  );
}
