import { create } from "zustand";
import { MfpClient, type EventNotification } from "@mcslteam/mcsl-protocol-ts";

import type { DaemonNodeEntry, InstanceSummary } from "../api/types.ts";

const NODES_STORAGE_KEY = "mcsl.nodes";

function loadNodes(): DaemonNodeEntry[] {
  try {
    const raw = localStorage.getItem(NODES_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    return Array.isArray(parsed) ? (parsed as DaemonNodeEntry[]) : [];
  } catch {
    return [];
  }
}

function saveNodes(nodes: DaemonNodeEntry[]) {
  localStorage.setItem(NODES_STORAGE_KEY, JSON.stringify(nodes));
}

export type ConnectionState = "disconnected" | "connecting" | "connected" | "reconnecting";

interface MfpState {
  nodes: DaemonNodeEntry[];
  activeNodeId: string | null;
  connState: ConnectionState;
  connError: string | null;
  client: MfpClient | null;
  instances: InstanceSummary[];
  lastCatalogSeq: number;
  discoveredRpcCount: number;
  addNode: (node: Omit<DaemonNodeEntry, "id">) => DaemonNodeEntry;
  removeNode: (id: string) => void;
  connectNode: (id: string) => Promise<void>;
  disconnect: () => void;
  refreshInstances: () => Promise<void>;
  syncEventsOrSnapshot: () => Promise<void>;
}

export const useMfpStore = create<MfpState>((set, get) => ({
  nodes: loadNodes(),
  activeNodeId: null,
  connState: "disconnected",
  connError: null,
  client: null,
  instances: [],
  lastCatalogSeq: 0,
  discoveredRpcCount: 0,

  addNode: (input) => {
    const entry: DaemonNodeEntry = {
      ...input,
      id: crypto.randomUUID(),
    };
    const next = [...get().nodes, entry];
    saveNodes(next);
    set({ nodes: next });
    return entry;
  },

  removeNode: (id) => {
    if (get().activeNodeId === id) get().disconnect();
    const next = get().nodes.filter((n) => n.id !== id);
    saveNodes(next);
    set({ nodes: next });
  },

  connectNode: async (id) => {
    const node = get().nodes.find((n) => n.id === id);
    if (!node) return;
    get().client?.close();
    set({ connState: "connecting", connError: null, activeNodeId: id });

    try {
      const url = node.token.trim()
        ? `${node.endpointUrl}${node.endpointUrl.includes("?") ? "&" : "?"}token=${encodeURIComponent(node.token.trim())}`
        : node.endpointUrl;
      const client = new MfpClient({ url });
      await client.connect();

      // Subscribe-Buffer + Snapshot + Cursor: subscribe first, then fetch snapshot.
      client.onEvent((ev: EventNotification) => {
        if (ev.method === "mcsl.event.instance.catalog.changed") {
          const seq = ev.params.sequence;
          if (seq > get().lastCatalogSeq) {
            set({ lastCatalogSeq: seq });
            void get().refreshInstances();
          }
        }
      });

      set({ client, connState: "connected", connError: null });
      await client.subscribe("mcsl.event.instance.catalog.changed");
      await get().refreshInstances();

      try {
        const discover = await client.request<{ methods?: unknown[] }>("rpc.discover", {});
        set({ discoveredRpcCount: discover.methods?.length ?? 0 });
      } catch {
        // Optional metadata call
      }
    } catch (err) {
      set({
        client: null,
        connState: "disconnected",
        connError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  disconnect: () => {
    get().client?.close();
    set({
      client: null,
      activeNodeId: null,
      connState: "disconnected",
      connError: null,
      instances: [],
      lastCatalogSeq: 0,
      discoveredRpcCount: 0,
    });
  },

  refreshInstances: async () => {
    const client = get().client;
    if (!client) return;
    const res = await client.request<{ instances: InstanceSummary[] }>(
      "mcsl.instance.catalog.get",
      {},
    );
    set({ instances: res.instances ?? [] });
  },

  syncEventsOrSnapshot: async () => {
    const client = get().client;
    if (!client) return;
    const replay = await client.request<{
      events: EventNotification[];
      gap_detected: boolean;
      latest_sequence: number;
    }>("mcsl.event.replay", {
      event: "mcsl.event.instance.catalog.changed",
      after_sequence: get().lastCatalogSeq,
    });
    if (replay.gap_detected) {
      await get().refreshInstances();
    } else if (replay.events.length > 0) {
      await get().refreshInstances();
    }
    set({ lastCatalogSeq: replay.latest_sequence });
  },
}));
