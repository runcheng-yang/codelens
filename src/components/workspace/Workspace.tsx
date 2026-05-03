import { useEffect } from "react";
import { useStore } from "@/store";
import TitleBar from "./TitleBar";
import StatusBar from "./StatusBar";
import FileTreePanel from "@/components/filetree/FileTreePanel";
import CenterPanel from "@/components/center/CenterPanel";
import CodeViewer from "@/components/editor/CodeViewer";

export default function Workspace() {
  const leftWidth = useStore((s) => s.leftPanelWidth);
  const centerWidth = useStore((s) => s.centerPanelWidth);
  const setLeftWidth = useStore((s) => s.setLeftPanelWidth);
  const setCenterWidth = useStore((s) => s.setCenterPanelWidth);
  const meta = useStore((s) => s.meta);

  useEffect(() => {
    // hook for future "auto-run analysis on open"
  }, [meta?.id]);

  return (
    <div className="flex flex-col h-full w-full">
      <TitleBar />
      <div className="flex flex-1 min-h-0">
        <div style={{ width: leftWidth }} className="border-r border-border-subtle">
          <FileTreePanel />
        </div>
        <Resizer onChange={(d) => setLeftWidth(leftWidth + d)} />
        <div style={{ width: centerWidth }} className="border-r border-border-subtle">
          <CenterPanel />
        </div>
        <Resizer onChange={(d) => setCenterWidth(centerWidth + d)} />
        <div className="flex-1 min-w-0">
          <CodeViewer />
        </div>
      </div>
      <StatusBar />
    </div>
  );
}

function Resizer({ onChange }: { onChange: (deltaPx: number) => void }) {
  return (
    <div
      className="w-1 cursor-col-resize bg-transparent hover:bg-accent/40"
      onMouseDown={(e) => {
        e.preventDefault();
        const startX = e.clientX;
        const onMove = (ev: MouseEvent) => {
          onChange(ev.clientX - startX);
        };
        const onUp = () => {
          document.removeEventListener("mousemove", onMove);
          document.removeEventListener("mouseup", onUp);
        };
        document.addEventListener("mousemove", onMove);
        document.addEventListener("mouseup", onUp);
      }}
    />
  );
}
