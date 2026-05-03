import { useStore } from "@/store";
import MarkdownView from "@/components/common/MarkdownView";
import { invoke, Channel } from "@tauri-apps/api/core";
import { useState } from "react";

export default function FileAnalysisTab() {
  const selected = useStore((s) => s.selectedFile);
  const projectId = useStore((s) => s.currentProjectId);
  const fileSummaries = useStore((s) => s.fileSummaries);
  const fileAnalyses = useStore((s) => s.fileAnalyses);
  const appendChunk = useStore((s) => s.appendFileAnalysisChunk);
  const finish = useStore((s) => s.finishFileAnalysis);
  const reset = useStore((s) => s.resetFileAnalysis);
  const toast = useStore((s) => s.toast);
  const [running, setRunning] = useState(false);

  if (!selected) {
    return (
      <div className="p-6 text-fg-muted">在左侧文件树选择一个文件查看 AI 解析。</div>
    );
  }

  const summary = fileSummaries[selected];
  const analysis = fileAnalyses[selected];

  const runAnalysis = async (deep: boolean) => {
    if (!projectId) return;
    setRunning(true);
    reset(selected);
    const chan = new Channel<string>();
    chan.onmessage = (chunk) => {
      appendChunk(selected, chunk);
    };
    try {
      await invoke("analyze_file", {
        projectId,
        relPath: selected,
        deep,
        onChunk: chan,
      });
      finish(selected);
    } catch (e) {
      toast(`解析失败：${e}`, "error");
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="p-6">
      <div className="mb-3 flex items-center gap-3">
        <code className="text-fg-accent">{selected}</code>
        <button
          onClick={() => runAnalysis(false)}
          disabled={running}
          className="ml-auto px-3 py-1 border border-border-subtle rounded text-sm hover:bg-bg-tertiary disabled:opacity-50"
        >
          快速解析
        </button>
        <button
          onClick={() => runAnalysis(true)}
          disabled={running}
          className="px-3 py-1 bg-accent hover:bg-accent-hover rounded text-sm text-white disabled:opacity-50"
        >
          深度解析
        </button>
      </div>

      {summary && (
        <div className="mb-4 p-3 border border-border-subtle rounded bg-bg-secondary">
          <div className="text-fg-muted text-xs mb-1">一句话摘要</div>
          <div className="text-fg-primary text-sm">{summary.oneLiner}</div>
          {summary.keySymbols && summary.keySymbols.length > 0 && (
            <div className="text-fg-muted text-xs mt-2">
              关键符号: {summary.keySymbols.join(", ")}
            </div>
          )}
        </div>
      )}

      {analysis ? (
        <MarkdownView content={analysis.contentMd} />
      ) : (
        <div className="text-fg-muted text-sm">
          点击上方按钮调用 AI 解析此文件。
        </div>
      )}
    </div>
  );
}
