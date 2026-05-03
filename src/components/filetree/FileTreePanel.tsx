import { useMemo } from "react";
import { Tree, type NodeRendererProps } from "react-arborist";
import * as Tooltip from "@radix-ui/react-tooltip";
import { useStore } from "@/store";
import type { FileTreeNode } from "@/store/projectSlice";

interface ArboristNode {
  id: string;
  name: string;
  path: string;
  isDir: boolean;
  children?: ArboristNode[];
}

function toArborist(node: FileTreeNode): ArboristNode {
  return {
    id: node.path || "/",
    name: node.name,
    path: node.path,
    isDir: node.isDir,
    children: node.isDir
      ? (node.children ?? []).map(toArborist)
      : undefined,
  };
}

export default function FileTreePanel() {
  const fileTree = useStore((s) => s.fileTree);
  const fileSummaries = useStore((s) => s.fileSummaries);
  const selectedFile = useStore((s) => s.selectedFile);
  const selectFile = useStore((s) => s.selectFile);

  const data = useMemo(() => {
    if (!fileTree) return [];
    const root = toArborist(fileTree);
    return root.children ?? [root];
  }, [fileTree]);

  if (!fileTree) {
    return (
      <div className="p-3 text-fg-muted text-xs">加载文件树中…</div>
    );
  }

  return (
    <Tooltip.Provider delayDuration={400}>
      <div className="h-full flex flex-col">
        <div className="px-3 py-2 text-xs uppercase tracking-wider text-fg-muted border-b border-border-subtle">
          文件
        </div>
        <div className="flex-1 min-h-0">
          <Tree<ArboristNode>
            data={data}
            openByDefault={false}
            width="100%"
            height={9999}
            indent={16}
            rowHeight={22}
            paddingTop={4}
            paddingBottom={4}
            selection={selectedFile ?? undefined}
            onSelect={(nodes) => {
              const n = nodes[0];
              if (n && !n.data.isDir) {
                selectFile(n.data.path);
              }
            }}
          >
            {(props: NodeRendererProps<ArboristNode>) => {
              const { node, style, dragHandle } = props;
              const summary = fileSummaries[node.data.path]?.oneLiner;
              const row = (
                <div
                  ref={dragHandle}
                  style={style}
                  className={`flex items-center px-2 cursor-pointer text-sm truncate ${
                    node.isSelected ? "bg-accent/30" : "hover:bg-bg-tertiary"
                  }`}
                  onClick={() => {
                    if (node.data.isDir) node.toggle();
                    else selectFile(node.data.path);
                  }}
                >
                  <span className="mr-1 text-fg-muted text-xs w-3 inline-block">
                    {node.data.isDir ? (node.isOpen ? "▾" : "▸") : ""}
                  </span>
                  <span className="mr-1.5">{node.data.isDir ? "📁" : "📄"}</span>
                  <span className="truncate">{node.data.name}</span>
                </div>
              );
              if (summary && !node.data.isDir) {
                return (
                  <Tooltip.Root>
                    <Tooltip.Trigger asChild>{row}</Tooltip.Trigger>
                    <Tooltip.Portal>
                      <Tooltip.Content
                        side="right"
                        sideOffset={4}
                        className="bg-bg-elevated text-fg-primary text-xs px-2 py-1 rounded shadow-xl max-w-sm"
                      >
                        {summary}
                      </Tooltip.Content>
                    </Tooltip.Portal>
                  </Tooltip.Root>
                );
              }
              return row;
            }}
          </Tree>
        </div>
      </div>
    </Tooltip.Provider>
  );
}
