import { useStore } from "@/store";

export default function LearningPathTab() {
  const lp = useStore((s) => s.learningPath);
  const selectFile = useStore((s) => s.selectFile);

  if (!lp || lp.steps.length === 0) {
    return (
      <div className="p-6 text-fg-muted">
        尚未生成学习路径，请先在「项目概览」运行全量分析。
      </div>
    );
  }

  return (
    <div className="p-6 space-y-3">
      {lp.steps.map((step) => (
        <div
          key={step.order}
          className="border border-border-subtle rounded p-3 hover:bg-bg-tertiary cursor-pointer"
          onClick={() => selectFile(step.file)}
        >
          <div className="flex items-baseline gap-2">
            <span className="text-fg-muted text-xs">第 {step.order} 步</span>
            <code className="text-fg-accent">{step.file}</code>
          </div>
          <div className="text-fg-primary text-sm mt-1">{step.why}</div>
          {step.prerequisites.length > 0 && (
            <div className="text-fg-muted text-xs mt-2">
              前置：
              {step.prerequisites.map((p) => (
                <code key={p} className="ml-1">
                  {p}
                </code>
              ))}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}
