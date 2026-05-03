import { useMemo, useEffect } from "react";
import {
  ReactFlow,
  Background,
  Controls,
  MiniMap,
  type Node,
  type Edge,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import dagre from "dagre";
import { useStore } from "@/store";
import { invoke } from "@tauri-apps/api/core";

interface GraphNode {
  id: string;
  label: string;
  inDegree: number;
  outDegree: number;
  lang?: string;
  oneLiner?: string;
}

interface GraphEdge {
  from: string;
  to: string;
  kind: string;
}

interface DepGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

const LANG_COLORS: Record<string, string> = {
  typescript: "#3178c6",
  javascript: "#f0db4f",
  python: "#3572a5",
  go: "#00add8",
  rust: "#dea584",
  java: "#b07219",
  cpp: "#f34b7d",
  c: "#555555",
  kotlin: "#a97bff",
  swift: "#ffac45",
  php: "#4f5d95",
  ruby: "#701516",
  css: "#563d7c",
  html: "#e34c26",
  shell: "#89e051",
  yaml: "#cb171e",
  json: "#292929",
  markdown: "#083fa1",
};
const DEFAULT_LANG_COLOR = "#6b7280";

function getNodeColor(lang?: string): string {
  if (!lang) return DEFAULT_LANG_COLOR;
  return LANG_COLORS[lang.toLowerCase()] ?? DEFAULT_LANG_COLOR;
}

function getNodeWidth(label: string, hasOneLiner: boolean): number {
  const base = Math.max(label.length * 7, 120);
  if (hasOneLiner) return Math.max(base, 200);
  return base;
}

function layout(nodes: Node[], edges: Edge[]) {
  const g = new dagre.graphlib.Graph();
  g.setDefaultEdgeLabel(() => ({}));
  g.setGraph({ rankdir: "LR", nodesep: 40, ranksep: 80 });

  nodes.forEach((n) => {
    const w = ((n.data as any).width as number) || 180;
    g.setNode(n.id, { width: w, height: 40 });
  });
  edges.forEach((e) => g.setEdge(e.source, e.target));
  dagre.layout(g);

  return nodes.map((n) => {
    const pos = g.node(n.id);
    const w = ((n.data as any).width as number) || 180;
    return {
      ...n,
      position: { x: pos.x - w / 2, y: pos.y - 20 },
    };
  });
}

export default function DependencyGraphTab() {
  const dep = useStore((s) => s.depGraph) as DepGraph | null;
  const projectId = useStore((s) => s.currentProjectId);
  const setDepGraph = useStore((s) => s.setDepGraph);
  const selectFile = useStore((s) => s.selectFile);

  // Auto-fetch from DB if store is empty but project has data
  useEffect(() => {
    if (!dep && projectId) {
      invoke<unknown>("get_dep_graph", { projectId })
        .then((g) => {
          if (g) setDepGraph(g as any);
        })
        .catch(() => {});
    }
  }, [dep, projectId, setDepGraph]);

  const { nodes, edges } = useMemo(() => {
    if (!dep) return { nodes: [], edges: [] };
    const nodes: Node[] = dep.nodes.map((n) => {
      const color = getNodeColor(n.lang);
      const shortLabel = n.label || n.id.split("/").pop() || n.id;
      const hasSummary = !!n.oneLiner;
      const width = getNodeWidth(shortLabel, hasSummary);
      const nodeHeight = hasSummary ? 52 : 36;

      return {
        id: n.id,
        data: {
          label: n.oneLiner
            ? `${shortLabel}\n${n.oneLiner}`
            : shortLabel,
          width,
          oneLiner: n.oneLiner,
          fullPath: n.id,
          inDegree: n.inDegree,
        },
        position: { x: 0, y: 0 },
        style: {
          background: color,
          color: "#ffffff",
          border: `2px solid ${color}`,
          borderRadius: 6,
          fontSize: 11,
          fontWeight: 600,
          padding: hasSummary ? "4px 8px" : "4px 8px",
          width,
          lineHeight: 1.3,
          textShadow: "0 1px 2px rgba(0,0,0,0.3)",
        },
      };
    });
    const edges: Edge[] = dep.edges.map((e, i) => ({
      id: `e${i}`,
      source: e.from,
      target: e.to,
      style: { stroke: "#0e639c", strokeWidth: 1.5 },
      animated: false,
    }));
    return { nodes: layout(nodes, edges), edges };
  }, [dep]);

  if (!dep || dep.nodes.length === 0) {
    return (
      <div className="p-6 text-fg-muted">
        尚未生成依赖图，请在「项目概览」运行全量分析。
      </div>
    );
  }

  return (
    <div className="h-full relative">
      <ReactFlow
        nodes={nodes}
        edges={edges}
        nodesDraggable={false}
        onNodeClick={(_, n) => selectFile(n.id)}
        fitView
        proOptions={{ hideAttribution: true }}
      >
        <Background color="#3e3e42" />
        <Controls />
        <MiniMap pannable zoomable />
      </ReactFlow>
      <div className="absolute bottom-12 left-2 flex flex-wrap gap-1.5 text-xs z-10 bg-bg-secondary/80 p-2 rounded border border-border-subtle">
        {Object.entries(LANG_COLORS).slice(0, 10).map(([lang, color]) => (
          <span key={lang} className="flex items-center gap-1 text-fg-muted">
            <span className="w-2.5 h-2.5 rounded-sm inline-block" style={{ background: color }} />
            {lang}
          </span>
        ))}
      </div>
    </div>
  );
}
