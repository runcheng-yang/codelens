import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { useStore } from "@/store";
import clsx from "clsx";

const GITHUB_RE = /^https?:\/\/(www\.)?github\.com\/[^/]+\/[^/]+(\.git)?\/?$/i;

export default function WelcomeScreen() {
  const [input, setInput] = useState("");
  const [dragOver, setDragOver] = useState(false);

  const loadFromGithub = useStore((s) => s.loadFromGithub);
  const loadFromLocal = useStore((s) => s.loadFromLocal);
  const loadFromZip = useStore((s) => s.loadFromZip);
  const openCached = useStore((s) => s.openCached);
  const refreshRecent = useStore((s) => s.refreshRecent);
  const recent = useStore((s) => s.recent);
  const loading = useStore((s) => s.loading);
  const loadError = useStore((s) => s.loadError);
  const apiKeyConfigured = useStore((s) => s.apiKeyConfigured);
  const setShowLLMDialog = useStore((s) => s.setShowLLMDialog);

  useEffect(() => {
    refreshRecent();
  }, [refreshRecent]);

  const handleSubmit = async () => {
    const trimmed = input.trim();
    if (!trimmed) return;
    if (!apiKeyConfigured) {
      setShowLLMDialog(true);
      return;
    }
    if (GITHUB_RE.test(trimmed)) {
      await loadFromGithub(trimmed);
    } else {
      // assume local directory
      await loadFromLocal(trimmed);
    }
  };

  const pickFolder = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择项目目录",
    });
    if (typeof selected === "string") {
      setInput(selected);
    }
  };

  const pickZip = async () => {
    const selected = await open({
      directory: false,
      multiple: false,
      title: "选择 ZIP 压缩包",
      filters: [{ name: "ZIP", extensions: ["zip"] }],
    });
    if (typeof selected === "string") {
      if (!apiKeyConfigured) {
        setShowLLMDialog(true);
        return;
      }
      await loadFromZip(selected);
    }
  };

  return (
    <div
      className={clsx(
        "flex-1 flex flex-col items-center justify-center px-8",
        dragOver && "bg-bg-secondary"
      )}
      onDragOver={(e) => {
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={async (e) => {
        e.preventDefault();
        setDragOver(false);
        // Web drop API only gives filename, not full path. Tauri 2 v2 plugin-fs
        // exposes paths via `e.dataTransfer.files` only on web; in Tauri use
        // window.__TAURI__ event "tauri://drop" which lands as plugin event.
        // For now, suggest user use the picker button.
        if (e.dataTransfer.files.length > 0) {
          const f = e.dataTransfer.files[0];
          // @ts-expect-error tauri augments File with path
          const p: string | undefined = f.path;
          if (p && p.toLowerCase().endsWith(".zip")) {
            if (!apiKeyConfigured) {
              setShowLLMDialog(true);
              return;
            }
            await loadFromZip(p);
          } else if (p) {
            await loadFromLocal(p);
          }
        }
      }}
    >
      <div className="w-full max-w-2xl">
        <div className="mb-10 text-center">
          <img
            src="/logo.svg"
            alt="CodeLens"
            className="w-12 h-12 mx-auto mb-3 rounded-xl"
          />
          <h1 className="text-3xl font-semibold text-fg-primary mb-1">
            CodeLens
          </h1>
          <p className="text-fg-muted text-sm">
            粘贴 GitHub 链接、选择本地目录或拖入 ZIP，AI 帮你读懂这个项目
          </p>
        </div>

        <div className="bg-bg-secondary border border-border-subtle rounded-md p-4">
          <div className="flex gap-2">
            <input
              type="text"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleSubmit();
              }}
              placeholder="https://github.com/owner/repo  或  /Users/.../my-project"
              className="flex-1 bg-bg-primary border border-border-subtle rounded px-3 py-2 text-fg-primary placeholder:text-fg-muted/60 focus:outline-none focus:border-accent"
              disabled={loading}
            />
            <button
              onClick={handleSubmit}
              disabled={loading || !input.trim()}
              className="px-4 py-2 bg-accent hover:bg-accent-hover disabled:opacity-50 disabled:cursor-not-allowed rounded text-white"
            >
              {loading ? "加载中…" : "开始解析"}
            </button>
          </div>

          <div className="flex gap-3 mt-3 text-sm">
            <button
              onClick={pickFolder}
              disabled={loading}
              className="text-fg-muted hover:text-fg-primary"
            >
              📁 选择本地目录
            </button>
            <button
              onClick={pickZip}
              disabled={loading}
              className="text-fg-muted hover:text-fg-primary"
            >
              📦 选择 ZIP 压缩包
            </button>
            <button
              onClick={() => setShowLLMDialog(true)}
              className="text-fg-muted hover:text-fg-primary ml-auto"
            >
              ⚙️ 大模型配置
            </button>
          </div>

          {loadError && (
            <div className="mt-3 text-red-400 text-sm">{loadError}</div>
          )}
        </div>

        {recent.length > 0 && (
          <div className="mt-8">
            <div className="text-fg-muted text-xs uppercase tracking-wider mb-2">
              最近打开
            </div>
            <ul className="space-y-1">
              {recent.slice(0, 8).map((p) => (
                <li key={p.id}>
                  <button
                    onClick={() => openCached(p.id)}
                    className="w-full text-left px-3 py-2 rounded hover:bg-bg-secondary text-fg-primary flex justify-between"
                  >
                    <span>{p.name}</span>
                    <span className="text-fg-muted text-xs">
                      {p.source} · {new Date(p.openedAt).toLocaleDateString()}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </div>
  );
}
