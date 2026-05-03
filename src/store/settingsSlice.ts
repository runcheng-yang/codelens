import type { StateCreator } from "zustand";
import type { AppStore } from "./index";
import { invoke } from "@tauri-apps/api/core";

export type ModelId = "deepseek-v4-flash" | "deepseek-v4-pro";

export interface AppSettings {
  apiKeyConfigured: boolean;
  defaultModel: ModelId;
  baseUrl: string;
  parallelism: number;
  costBudgetUSD: number | null;
}

export interface SettingsSlice {
  apiKeyConfigured: boolean | null; // null = unknown until loaded
  defaultModel: ModelId;
  baseUrl: string;
  parallelism: number;
  costBudgetUSD: number | null;
  showLLMDialog: boolean;
  setShowLLMDialog: (show: boolean) => void;
  loadSettings: () => Promise<void>;
  saveSettings: (
    patch: Partial<AppSettings>,
    apiKey?: string
  ) => Promise<void>;
  testApiKey: (apiKey: string, model: ModelId) => Promise<boolean>;
}

export const createSettingsSlice: StateCreator<
  AppStore,
  [["zustand/subscribeWithSelector", never], ["zustand/immer", never]],
  [],
  SettingsSlice
> = (set, _get) => ({
  apiKeyConfigured: null,
  defaultModel: "deepseek-v4-flash",
  baseUrl: "https://api.deepseek.com/v1",
  parallelism: 6,
  costBudgetUSD: null,
  showLLMDialog: false,

  setShowLLMDialog: (show) =>
    set((s) => {
      s.showLLMDialog = show;
    }),

  loadSettings: async () => {
    try {
      const settings = await invoke<AppSettings>("get_settings");
      set((s) => {
        s.apiKeyConfigured = settings.apiKeyConfigured;
        s.defaultModel = settings.defaultModel;
        s.baseUrl = settings.baseUrl;
        s.parallelism = settings.parallelism;
        s.costBudgetUSD = settings.costBudgetUSD;
      });
    } catch (e) {
      console.error("loadSettings failed", e);
      set((s) => {
        s.apiKeyConfigured = false;
      });
    }
  },

  saveSettings: async (patch, apiKey) => {
    const current = _get();
    const merged: AppSettings = {
      apiKeyConfigured: current.apiKeyConfigured ?? false,
      defaultModel: patch.defaultModel ?? current.defaultModel,
      baseUrl: patch.baseUrl ?? current.baseUrl,
      parallelism: patch.parallelism ?? current.parallelism,
      costBudgetUSD: patch.costBudgetUSD ?? current.costBudgetUSD,
    };
    await invoke("save_settings", { settings: merged, apiKey: apiKey ?? null });
    set((s) => {
      s.defaultModel = merged.defaultModel;
      s.baseUrl = merged.baseUrl;
      s.parallelism = merged.parallelism;
      s.costBudgetUSD = merged.costBudgetUSD;
      if (apiKey && apiKey.length > 0) {
        s.apiKeyConfigured = true;
      }
    });
  },

  testApiKey: async (apiKey, model) => {
    return invoke<boolean>("test_api_key", { apiKey, model });
  },
});
