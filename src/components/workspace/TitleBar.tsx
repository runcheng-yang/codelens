import { useStore } from "@/store";

export default function TitleBar() {
  const meta = useStore((s) => s.meta);
  const closeProject = useStore((s) => s.closeProject);
  const setShowLLMDialog = useStore((s) => s.setShowLLMDialog);

  return (
    <div className="h-9 flex items-center px-3 border-b border-border-subtle bg-bg-secondary text-sm">
      <button
        onClick={closeProject}
        className="text-fg-muted hover:text-fg-primary mr-3"
        title="返回欢迎页"
      >
        ◀
      </button>
      <div className="flex-1 truncate text-fg-primary">
        {meta?.name ?? "（无项目）"}
        {meta && (
          <span className="text-fg-muted ml-2 text-xs">
            {meta.source} · {meta.sourceRef}
          </span>
        )}
      </div>
      <button
        onClick={() => setShowLLMDialog(true)}
        className="text-fg-muted hover:text-fg-primary text-xs"
      >
        ⚙️
      </button>
    </div>
  );
}
