import { useEffect, useState } from "react";
import Editor from "@monaco-editor/react";
import { useStore } from "@/store";
import { invoke } from "@tauri-apps/api/core";
import { extToMonacoLanguage } from "@/lib/lang";

interface FileContent {
  content: string;
  language: string;
}

export default function CodeViewer() {
  const projectId = useStore((s) => s.currentProjectId);
  const selected = useStore((s) => s.selectedFile);
  const pinFile = useStore((s) => s.pinFile);
  const toast = useStore((s) => s.toast);

  const [fc, setFc] = useState<FileContent | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const load = async () => {
      if (!projectId || !selected) {
        setFc(null);
        return;
      }
      setLoading(true);
      try {
        const res = await invoke<FileContent>("read_file", {
          projectId,
          relPath: selected,
        });
        if (!cancelled) setFc(res);
      } catch (e) {
        if (!cancelled) toast(`读取失败：${e}`, "error");
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    load();
    return () => {
      cancelled = true;
    };
  }, [projectId, selected, toast]);

  if (!selected) {
    return (
      <div className="h-full flex items-center justify-center text-fg-muted text-sm">
        选择左侧文件查看代码
      </div>
    );
  }

  if (loading || !fc) {
    return <div className="p-3 text-fg-muted text-xs">加载中…</div>;
  }

  const lang = extToMonacoLanguage(selected) || fc.language || "plaintext";

  return (
    <div className="h-full flex flex-col">
      <div className="h-9 flex items-center px-3 border-b border-border-subtle bg-bg-secondary text-xs">
        <code className="text-fg-accent flex-1 truncate">{selected}</code>
        <button
          onClick={() => pinFile(selected)}
          className="text-fg-muted hover:text-fg-primary ml-2"
          title="固定到对话上下文"
        >
          📌 Pin
        </button>
      </div>
      <div className="flex-1 min-h-0">
        <Editor
          height="100%"
          theme="vs-dark"
          language={lang}
          value={fc.content}
          options={{
            readOnly: true,
            minimap: { enabled: true },
            fontSize: 13,
            wordWrap: "on",
            scrollBeyondLastLine: false,
          }}
        />
      </div>
    </div>
  );
}
