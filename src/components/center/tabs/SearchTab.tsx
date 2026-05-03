import { useStore } from "@/store";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";

export default function SearchTab() {
  const projectId = useStore((s) => s.currentProjectId);
  const query = useStore((s) => s.query);
  const mode = useStore((s) => s.mode);
  const results = useStore((s) => s.results);
  const isSearching = useStore((s) => s.isSearching);
  const setQuery = useStore((s) => s.setQuery);
  const setMode = useStore((s) => s.setMode);
  const setResults = useStore((s) => s.setResults);
  const setSearching = useStore((s) => s.setSearching);
  const selectFile = useStore((s) => s.selectFile);
  const toast = useStore((s) => s.toast);
  const [local, setLocal] = useState(query);

  const run = async () => {
    if (!projectId || !local.trim()) return;
    setQuery(local);
    setSearching(true);
    try {
      const hits = await invoke<typeof results>("search_query", {
        projectId,
        query: local,
        mode,
        limit: 30,
      });
      setResults(hits);
    } catch (e) {
      toast(`搜索失败：${e}`, "error");
    } finally {
      setSearching(false);
    }
  };

  return (
    <div className="h-full flex flex-col">
      <div className="p-3 border-b border-border-subtle flex gap-2">
        <input
          value={local}
          onChange={(e) => setLocal(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") run();
          }}
          placeholder="搜索关键字、符号、自然语言…"
          className="flex-1 bg-bg-primary border border-border-subtle rounded px-3 py-1.5 text-sm focus:outline-none focus:border-accent"
        />
        <select
          value={mode}
          onChange={(e) => setMode(e.target.value as "lexical" | "semantic")}
          className="bg-bg-primary border border-border-subtle rounded px-2 text-sm"
        >
          <option value="lexical">词法 (BM25)</option>
          <option value="semantic">语义 (BM25 + LLM 重排)</option>
        </select>
        <button
          onClick={run}
          disabled={isSearching || !local.trim()}
          className="px-3 py-1.5 bg-accent hover:bg-accent-hover disabled:opacity-50 rounded text-white text-sm"
        >
          {isSearching ? "…" : "搜索"}
        </button>
      </div>
      <div className="flex-1 min-h-0 overflow-auto">
        {results.length === 0 && !isSearching && (
          <div className="p-6 text-fg-muted text-sm">无结果。</div>
        )}
        {results.map((r) => (
          <div
            key={r.path}
            className="px-4 py-2 border-b border-border-subtle cursor-pointer hover:bg-bg-tertiary"
            onClick={() => selectFile(r.path)}
          >
            <div className="flex justify-between">
              <code className="text-fg-accent">{r.path}</code>
              <span className="text-fg-muted text-xs">
                score {r.score.toFixed(2)}
              </span>
            </div>
            <div className="text-fg-muted text-xs mt-1 line-clamp-2 whitespace-pre-wrap">
              {r.snippet}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
