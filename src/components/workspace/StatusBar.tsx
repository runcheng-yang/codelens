import { useStore } from "@/store";

export default function StatusBar() {
  const progress = useStore((s) => s.globalProgress);
  const status = useStore((s) => s.analysisStatus);
  const pp = useStore((s) => s.pipelineProgress);
  const model = useStore((s) => s.defaultModel);

  return (
    <div className="h-6 flex items-center px-3 border-t border-border-subtle bg-bg-secondary text-xs text-fg-muted">
      <span className="mr-3">模型: {model}</span>
      <span className="mr-3">状态: {status}</span>
      {pp.totalFiles > 0 && (
        <span className="mr-3">
          摘要进度: {pp.summarized}/{pp.totalFiles}
        </span>
      )}
      {progress && (
        <span className="ml-auto">
          {progress.stage}: {progress.message} ({progress.percent.toFixed(0)}%)
        </span>
      )}
    </div>
  );
}
