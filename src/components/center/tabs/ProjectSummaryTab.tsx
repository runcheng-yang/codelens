import { useStore } from "@/store";
import MarkdownView from "@/components/common/MarkdownView";
import { invoke, Channel } from "@tauri-apps/api/core";
import { useState, useRef } from "react";

interface ProgressEvent {
  stage: string;
  message: string;
  percent: number;
}

const STAGE_LABELS: Record<string, string> = {
  deps: "提取依赖关系",
  summarize: "AI 分析文件摘要",
  summary: "生成项目说明",
  learning: "生成学习路径",
  index: "构建搜索索引",
  done: "完成",
};

function ProgressBar({ current }: { current: ProgressEvent }) {
  const label = STAGE_LABELS[current.stage] || current.stage;
  return (
    <div className="w-full mt-4 space-y-2">
      <div className="flex justify-between text-xs text-fg-muted">
        <span>{label}</span>
        <span>{Math.round(current.percent)}%</span>
      </div>
      <div className="w-full h-2 bg-bg-tertiary rounded-full overflow-hidden">
        <div
          className="h-full bg-accent rounded-full transition-all duration-500 ease-out"
          style={{ width: `${Math.min(current.percent, 100)}%` }}
        />
      </div>
      <p className="text-xs text-fg-muted">{current.message}</p>
    </div>
  );
}

export default function ProjectSummaryTab() {
  const summary = useStore((s) => s.projectSummary);
  const projectId = useStore((s) => s.currentProjectId);
  const status = useStore((s) => s.analysisStatus);
  const setStatus = useStore((s) => s.setAnalysisStatus);
  const setDepGraph = useStore((s) => s.setDepGraph);
  const setLearningPath = useStore((s) => s.setLearningPath);
  const refreshProjectSummary = useStore((s) => s.refreshProjectSummary);
  const toast = useStore((s) => s.toast);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const progressRef = useRef<ProgressEvent | null>(null);

  const handleRun = async () => {
    if (!projectId) return;
    setRunning(true);
    setStatus("running");
    setProgress({ stage: "deps", message: "准备中…", percent: 0 });

    const chan = new Channel<ProgressEvent>();
    chan.onmessage = (p) => {
      setProgress(p);
      progressRef.current = p;
    };

    try {
      await invoke("run_full_analysis", {
        projectId,
        onProgress: chan,
      });
      // Refresh all analysis results from DB after pipeline completes
      await refreshProjectSummary(projectId);
      const [graph, path] = await Promise.all([
        invoke<unknown>("get_dep_graph", { projectId }).catch(() => null),
        invoke<unknown>("get_learning_path", { projectId }).catch(() => null),
      ]);
      if (graph) setDepGraph(graph as any);
      if (path) setLearningPath(path as any);
      setProgress({ stage: "done", message: "全量分析完成", percent: 100 });
      setStatus("done");
      toast("全量分析完成", "success");
    } catch (e) {
      toast(`分析失败：${e}`, "error");
      setStatus("error");
    } finally {
      setRunning(false);
    }
  };

  if (!summary) {
    return (
      <div className="p-6 flex flex-col items-start gap-4">
        <div className="text-fg-muted">尚未生成项目概览。</div>
        <button
          onClick={handleRun}
          disabled={running || status === "running"}
          className="px-4 py-2 bg-accent hover:bg-accent-hover disabled:opacity-50 disabled:cursor-not-allowed rounded text-white text-sm"
        >
          {running ? "分析中…" : "开始全量分析"}
        </button>
        {running && progress && <ProgressBar current={progress} />}
      </div>
    );
  }

  // Handle potential null/undefined fields gracefully
  const techStack = summary.techStack || [];
  const entryPoints = summary.entryPoints || [];
  const modules = summary.modules || [];

  const md = `# ${summary.name}

${summary.purpose}

## 技术栈

${techStack.length > 0 ? techStack.map((t: string) => `- ${t}`).join("\n") : "（暂无数据）"}

## 架构概览

${summary.architectureMd || "（暂无数据）"}

## 入口

${entryPoints.length > 0 ? entryPoints.map((e: string) => `- \`${e}\``).join("\n") : "（暂无数据）"}

## 模块

${modules.length > 0
  ? modules
      .map(
        (m: { name: string; role: string; files?: string[] }) =>
          `### ${m.name}\n\n${m.role}\n\n${(m.files || [])
            .slice(0, 5)
            .map((f: string) => `- \`${f}\``)
            .join("\n")}`
      )
      .join("\n\n")
  : "（暂无数据）"}

${summary.howToRun ? `## 如何运行\n\n${summary.howToRun}` : ""}
`;

  return (
    <div className="p-6">
      {running && progress && (
        <div className="mb-4 p-3 bg-bg-secondary rounded border border-border-subtle">
          <ProgressBar current={progress} />
        </div>
      )}
      {!running && (
        <button
          onClick={handleRun}
          disabled={running}
          className="mb-4 px-4 py-2 bg-accent hover:bg-accent-hover disabled:opacity-50 rounded text-white text-sm"
        >
          重新分析
        </button>
      )}
      <MarkdownView content={md} />
    </div>
  );
}
