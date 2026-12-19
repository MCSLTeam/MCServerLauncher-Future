import { create } from "zustand";
import { MfpClient, type EventNotification, type MfpConnectionState } from "@mcslteam/mcsl-protocol-ts";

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

export interface NodeConnection {
  nodeId: string;
  connState: ConnectionState;
  connError: string | null;
  client: MfpClient | null;
  instances: InstanceSummary[];
  lastCatalogSeq: number;
  discoveredRpcCount: number;
}

function emptyConnection(nodeId: string): NodeConnection {
  return {
    nodeId,
    connState: "disconnected",
    connError: null,
    client: null,
    instances: [],
    lastCatalogSeq: 0,
    discoveredRpcCount: 0,
  };
}

function mapClientState(state: MfpConnectionState): ConnectionState {
  if (state === "connected") return "connected";
  if (state === "reconnecting") return "reconnecting";
  if (state === "connecting") return "connecting";
  return "disconnected";
}

function activeSnapshot(connections: Record<string, NodeConnection>, activeNodeId: string | null) {
  const active = activeNodeId ? connections[activeNodeId] : undefined;
  return {
    connState: active?.connState ?? ("disconnected" as ConnectionState),
    connError: active?.connError ?? null,
    client: active?.client ?? null,
    instances: active?.instances ?? [],
    lastCatalogSeq: active?.lastCatalogSeq ?? 0,
    discoveredRpcCount: active?.discoveredRpcCount ?? 0,
  };
}

interface MfpState {
  nodes: DaemonNodeEntry[];
  connections: Record<string, NodeConnection>;
  activeNodeId: string | null;
  connState: ConnectionState;
  connError: string | null;
  client: MfpClient | null;
  instances: InstanceSummary[];
  lastCatalogSeq: number;
  discoveredRpcCount: number;
  addNode: (node: Omit<DaemonNodeEntry, "id">) => DaemonNodeEntry;
  removeNode: (id: string) => void;
  setActiveNode: (id: string) => void;
  connectNode: (id: string) => Promise<void>;
  disconnectNode: (id: string) => void;
  disconnect: () => void;
  refreshInstances: (nodeId?: string) => Promise<void>;
  syncEventsOrSnapshot: (nodeId?: string) => Promise<void>;
}

export const useMfpStore = create<MfpState>((set, get) => {
  const patchConnection = (nodeId: string, patch: Partial<NodeConnection>) => {
    const prev = get().connections;
    const current = prev[nodeId] ?? emptyConnection(nodeId);
    const connections = { ...prev, [nodeId]: { ...current, ...patch } };
    const activeNodeId = get().activeNodeId;
    set({
      connections,
      ...(activeNodeId === nodeId ? activeSnapshot(connections, activeNodeId) : {}),
    });
  };

  return {
    nodes: loadNodes(),
    connections: {},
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
      get().connections[id]?.client?.close();
      const connections = { ...get().connections };
      delete connections[id];
      const next = get().nodes.filter((n) => n.id !== id);
      saveNodes(next);
      const activeNodeId = get().activeNodeId === id ? null : get().activeNodeId;
      set({
        nodes: next,
        connections,
        activeNodeId,
        ...activeSnapshot(connections, activeNodeId),
      });
    },

    setActiveNode: (id) => {
      const connections = get().connections;
      set({
        activeNodeId: id,
        ...activeSnapshot(connections, id),
      });
    },

    connectNode: async (id) => {
      const node = get().nodes.find((n) => n.id === id);
      if (!node) return;
      get().connections[id]?.client?.close();

      // Switch active node while keeping other nodes' connections alive in the pool.
      set({ activeNodeId: id });
      patchConnection(id, { connState: "connecting", connError: null, client: null });

      try {
        const url = node.token.trim()
          ? `${node.endpointUrl}${node.endpointUrl.includes("?") ? "&" : "?"}token=${encodeURIComponent(node.token.trim())}`
          : node.endpointUrl;
        const client = new MfpClient({
          url,
          autoReconnect: true,
          initialReconnectDelayMs: 500,
          maxReconnectDelayMs: 15_000,
          onStateChange: (nextState) => {
            patchConnection(id, { connState: mapClientState(nextState) });
          },
          onGapDetected: () => {
            void get().refreshInstances(id);
          },
        });
        await client.connect();

        // Subscribe-Buffer + Snapshot + Cursor: subscribe first, then fetch snapshot.
        client.onEvent((ev: EventNotification) => {
          if (ev.method === "mcsl.event.instance.catalog.changed") {
            const seq = ev.params.sequence;
            const prevSeq = get().connections[id]?.lastCatalogSeq ?? 0;
            if (seq > prevSeq) {
              patchConnection(id, { lastCatalogSeq: seq });
              void get().refreshInstances(id);
            }
          }
        });

        patchConnection(id, { client, connState: "connected", connError: null });
        await client.subscribe("mcsl.event.instance.catalog.changed");
        await get().refreshInstances(id);

        try {
          const discover = await client.request<{ methods?: unknown[] }>("rpc.discover", {});
          patchConnection(id, { discoveredRpcCount: discover.methods?.length ?? 0 });
        } catch {
          // Optional metadata call
        }
      } catch (err) {
        patchConnection(id, {
          client: null,
          connState: "disconnected",
          connError: err instanceof Error ? err.message : String(err),
        });
      }
    },

    disconnectNode: (id) => {
      get().connections[id]?.client?.close();
      patchConnection(id, {
        client: null,
        connState: "disconnected",
        connError: null,
        instances: [],
        lastCatalogSeq: 0,
        discoveredRpcCount: 0,
      });
    },

    disconnect: () => {
      const id = get().activeNodeId;
      if (id) {
        get().disconnectNode(id);
      }
    },

    refreshInstances: async (nodeId) => {
      const targetId = nodeId ?? get().activeNodeId;
      if (!targetId) return;
      const client = get().connections[targetId]?.client;
      if (!client) return;
      const res = await client.request<{ instances: InstanceSummary[] }>(
        "mcsl.instance.catalog.get",
        {},
      );
      patchConnection(targetId, { instances: res.instances ?? [] });
    },

    syncEventsOrSnapshot: async (nodeId) => {
      const targetId = nodeId ?? get().activeNodeId;
      if (!targetId) return;
      const conn = get().connections[targetId];
      if (!conn?.client) return;
      const replay = await conn.client.request<{
        events: EventNotification[];
        gap_detected: boolean;
        latest_sequence: number;
      }>("mcsl.event.replay", {
        event: "mcsl.event.instance.catalog.changed",
        after_sequence: conn.lastCatalogSeq,
      });
      if (replay.gap_detected || replay.events.length > 0) {
        await get().refreshInstances(targetId);
      }
      patchConnection(targetId, { lastCatalogSeq: replay.latest_sequence });
    },
  };
});
