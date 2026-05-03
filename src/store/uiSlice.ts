import type { StateCreator } from "zustand";
import type { AppStore } from "./index";

export type CenterTab =
  | "summary"
  | "learning"
  | "file"
  | "chat"
  | "graph"
  | "search";

export interface ProgressInfo {
  stage: string;
  percent: number;
  message: string;
}

export interface UiSlice {
  activeTab: CenterTab;
  selectedFile: string | null;
  expandedDirs: Set<string>;
  leftPanelWidth: number;
  centerPanelWidth: number;
  globalProgress: ProgressInfo | null;
  toasts: Array<{ id: string; kind: "info" | "error" | "success"; text: string }>;

  setActiveTab: (t: CenterTab) => void;
  selectFile: (path: string | null) => void;
  toggleDir: (path: string) => void;
  setLeftPanelWidth: (w: number) => void;
  setCenterPanelWidth: (w: number) => void;
  setGlobalProgress: (p: ProgressInfo | null) => void;
  toast: (text: string, kind?: "info" | "error" | "success") => void;
  dismissToast: (id: string) => void;
}

export const createUiSlice: StateCreator<
  AppStore,
  [["zustand/subscribeWithSelector", never], ["zustand/immer", never]],
  [],
  UiSlice
> = (set) => ({
  activeTab: "summary",
  selectedFile: null,
  expandedDirs: new Set<string>(),
  leftPanelWidth: 260,
  centerPanelWidth: 480,
  globalProgress: null,
  toasts: [],

  setActiveTab: (t) =>
    set((s) => {
      s.activeTab = t;
    }),

  selectFile: (path) =>
    set((s) => {
      s.selectedFile = path;
      if (path) s.activeTab = "file";
    }),

  toggleDir: (path) =>
    set((s) => {
      if (s.expandedDirs.has(path)) s.expandedDirs.delete(path);
      else s.expandedDirs.add(path);
    }),

  setLeftPanelWidth: (w) =>
    set((s) => {
      s.leftPanelWidth = Math.max(160, Math.min(600, w));
    }),

  setCenterPanelWidth: (w) =>
    set((s) => {
      s.centerPanelWidth = Math.max(280, Math.min(1000, w));
    }),

  setGlobalProgress: (p) =>
    set((s) => {
      s.globalProgress = p;
    }),

  toast: (text, kind = "info") =>
    set((s) => {
      s.toasts.push({ id: crypto.randomUUID(), kind, text });
    }),

  dismissToast: (id) =>
    set((s) => {
      s.toasts = s.toasts.filter((t) => t.id !== id);
    }),
});
