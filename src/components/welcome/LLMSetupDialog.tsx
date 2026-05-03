import { useState, useEffect } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { useStore } from "@/store";
import type { ModelId } from "@/store/settingsSlice";

export default function LLMSetupDialog() {
  const showLLMDialog = useStore((s) => s.showLLMDialog);
  const setShowLLMDialog = useStore((s) => s.setShowLLMDialog);
  const baseUrl = useStore((s) => s.baseUrl);
  const defaultModel = useStore((s) => s.defaultModel);
  const apiKeyConfigured = useStore((s) => s.apiKeyConfigured);
  const saveSettings = useStore((s) => s.saveSettings);
  const testApiKey = useStore((s) => s.testApiKey);
  const toast = useStore((s) => s.toast);

  const [apiKey, setApiKey] = useState("");
  const [url, setUrl] = useState(baseUrl);
  const [model, setModel] = useState<ModelId>(defaultModel);
  const [testing, setTesting] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (showLLMDialog) {
      setUrl(baseUrl);
      setModel(defaultModel);
      setApiKey("");
    }
  }, [showLLMDialog, baseUrl, defaultModel]);

  const handleTest = async () => {
    if (!apiKey) {
      toast("请先输入 API Key", "error");
      return;
    }
    setTesting(true);
    try {
      const ok = await testApiKey(apiKey, model);
      toast(ok ? "API Key 验证成功" : "API Key 验证失败", ok ? "success" : "error");
    } catch (e) {
      toast(`验证失败：${e}`, "error");
    } finally {
      setTesting(false);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await saveSettings(
        { baseUrl: url, defaultModel: model },
        apiKey || undefined
      );
      toast("设置已保存", "success");
      setShowLLMDialog(false);
    } catch (e) {
      toast(`保存失败：${e}`, "error");
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog.Root
      open={showLLMDialog}
      onOpenChange={(open) => {
        // Don't allow closing if api key is not yet configured
        if (!open && apiKeyConfigured === false && !apiKey) return;
        setShowLLMDialog(open);
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 bg-black/60" />
        <Dialog.Content className="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 bg-bg-secondary border border-border-subtle rounded-lg p-6 w-[480px] shadow-2xl">
          <Dialog.Title className="text-lg font-semibold text-fg-primary">
            大模型配置
          </Dialog.Title>
          <Dialog.Description className="text-fg-muted text-sm mt-1">
            配置 DeepSeek API（OpenAI 兼容协议）
          </Dialog.Description>

          <div className="mt-5 space-y-4">
            <div>
              <label className="block text-sm text-fg-primary mb-1">
                API Key
                {apiKeyConfigured && (
                  <span className="text-fg-muted ml-2 text-xs">
                    (已配置，留空保留)
                  </span>
                )}
              </label>
              <input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                placeholder="sk-..."
                className="w-full bg-bg-primary border border-border-subtle rounded px-3 py-2 text-fg-primary focus:outline-none focus:border-accent"
              />
            </div>

            <div>
              <label className="block text-sm text-fg-primary mb-1">
                Base URL
              </label>
              <input
                type="text"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                className="w-full bg-bg-primary border border-border-subtle rounded px-3 py-2 text-fg-primary focus:outline-none focus:border-accent"
              />
            </div>

            <div>
              <label className="block text-sm text-fg-primary mb-1">
                默认模型
              </label>
              <div className="flex gap-2">
                <button
                  onClick={() => setModel("deepseek-v4-flash")}
                  className={`flex-1 px-3 py-2 rounded border text-sm ${
                    model === "deepseek-v4-flash"
                      ? "border-accent bg-accent/10 text-fg-primary"
                      : "border-border-subtle text-fg-muted"
                  }`}
                >
                  Flash V4
                  <div className="text-xs opacity-70 mt-1">快速、省 token</div>
                </button>
                <button
                  onClick={() => setModel("deepseek-v4-pro")}
                  className={`flex-1 px-3 py-2 rounded border text-sm ${
                    model === "deepseek-v4-pro"
                      ? "border-accent bg-accent/10 text-fg-primary"
                      : "border-border-subtle text-fg-muted"
                  }`}
                >
                  Pro V4
                  <div className="text-xs opacity-70 mt-1">深度推理</div>
                </button>
              </div>
            </div>
          </div>

          <div className="mt-6 flex gap-2 justify-end">
            <button
              onClick={handleTest}
              disabled={testing || !apiKey}
              className="px-3 py-1.5 border border-border-subtle rounded text-fg-primary hover:bg-bg-tertiary disabled:opacity-50 text-sm"
            >
              {testing ? "测试中…" : "测试连接"}
            </button>
            {apiKeyConfigured && (
              <button
                onClick={() => setShowLLMDialog(false)}
                className="px-3 py-1.5 border border-border-subtle rounded text-fg-muted hover:bg-bg-tertiary text-sm"
              >
                取消
              </button>
            )}
            <button
              onClick={handleSave}
              disabled={saving || (!apiKeyConfigured && !apiKey)}
              className="px-4 py-1.5 bg-accent hover:bg-accent-hover disabled:opacity-50 rounded text-white text-sm"
            >
              {saving ? "保存中…" : "保存"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
