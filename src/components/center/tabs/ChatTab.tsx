import { useStore } from "@/store";
import MarkdownView from "@/components/common/MarkdownView";
import { invoke, Channel } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

interface ChatChunk {
  delta: string;
}

export default function ChatTab() {
  const projectId = useStore((s) => s.currentProjectId);
  const conv = useStore((s) => s.conversations);
  const currentId = useStore((s) => s.currentConversationId);
  const startNew = useStore((s) => s.startNewConversation);
  const setCurrent = useStore((s) => s.setCurrentConversation);
  const appendMessage = useStore((s) => s.appendMessage);
  const appendChunk = useStore((s) => s.appendChunkToLast);
  const setPending = useStore((s) => s.setPending);
  const pending = useStore((s) => s.pendingResponse);
  const pinned = useStore((s) => s.attachedFiles);
  const unpinFile = useStore((s) => s.unpinFile);
  const defaultModel = useStore((s) => s.defaultModel);
  const toast = useStore((s) => s.toast);

  const [text, setText] = useState("");

  useEffect(() => {
    const init = async () => {
      if (projectId && !currentId) {
        try {
          const id = await invoke<string>("chat_new", { projectId });
          startNew(id);
        } catch (e) {
          console.error(e);
        }
      }
    };
    init();
  }, [projectId, currentId, startNew]);

  const messages = currentId ? conv[currentId] ?? [] : [];

  const send = async () => {
    if (!projectId || !currentId || !text.trim() || pending) return;
    const userMsg = {
      id: crypto.randomUUID(),
      role: "user" as const,
      content: text.trim(),
      createdAt: Date.now(),
    };
    appendMessage(currentId, userMsg);
    appendMessage(currentId, {
      id: crypto.randomUUID(),
      role: "assistant",
      content: "",
      createdAt: Date.now(),
    });
    const sendText = text.trim();
    setText("");
    setPending(true);

    const chan = new Channel<ChatChunk>();
    chan.onmessage = (c) => {
      appendChunk(currentId, c.delta);
    };

    try {
      await invoke("chat_send", {
        projectId,
        conversationId: currentId,
        message: sendText,
        contextFiles: pinned,
        model: defaultModel,
        onChunk: chan,
      });
    } catch (e) {
      toast(`聊天失败：${e}`, "error");
    } finally {
      setPending(false);
    }
  };

  return (
    <div className="h-full flex flex-col">
      <div className="flex items-center gap-2 px-3 py-2 border-b border-border-subtle">
        <button
          onClick={async () => {
            if (!projectId) return;
            const id = await invoke<string>("chat_new", { projectId });
            startNew(id);
            setCurrent(id);
          }}
          className="text-xs text-fg-muted hover:text-fg-primary"
        >
          + 新会话
        </button>
        <div className="flex-1 flex flex-wrap gap-1">
          {pinned.map((p) => (
            <button
              key={p}
              onClick={() => unpinFile(p)}
              className="text-xs px-2 py-0.5 bg-bg-tertiary rounded hover:bg-bg-elevated"
              title="点击取消固定"
            >
              📌 {p} ✕
            </button>
          ))}
        </div>
      </div>
      <div className="flex-1 min-h-0 overflow-auto p-4 space-y-4">
        {messages.map((m) => (
          <div
            key={m.id}
            className={`${
              m.role === "user" ? "text-fg-primary" : "text-fg-primary"
            }`}
          >
            <div className="text-xs text-fg-muted mb-1">
              {m.role === "user" ? "你" : "AI"}
            </div>
            <MarkdownView content={m.content || (pending && m.role === "assistant" ? "_思考中…_" : "")} />
          </div>
        ))}
      </div>
      <div className="border-t border-border-subtle p-3 flex gap-2">
        <textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
            }
          }}
          rows={2}
          placeholder="向 AI 提问关于这个项目的任何问题…"
          className="flex-1 bg-bg-primary border border-border-subtle rounded px-3 py-2 text-sm resize-none focus:outline-none focus:border-accent"
        />
        <button
          onClick={send}
          disabled={pending || !text.trim()}
          className="px-4 py-2 bg-accent hover:bg-accent-hover disabled:opacity-50 rounded text-white text-sm"
        >
          {pending ? "…" : "发送"}
        </button>
      </div>
    </div>
  );
}
