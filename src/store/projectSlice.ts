import type { StateCreator } from "zustand";
import type { AppStore } from "./index";
import { invoke } from "@tauri-apps/api/core";

export interface FileTreeNode {
  name: string;
  path: string; // relative
  isDir: boolean;
  size?: number;
  language?: string;
  children?: FileTreeNode[];
}

export interface ProjectMeta {
  id: string;
  name: string;
  source: "github" | "zip" | "local";
  sourceRef: string; // url, zip path, or dir path
  openedAt: number;
}

export interface FileSummary {
  path: string;
  oneLiner: string;
  summary?: string;
  keySymbols?: string[];
  externalDeps?: string[];
}

export interface ProjectSlice {
  currentProjectId: string | null;
  meta: ProjectMeta | null;
  fileTree: FileTreeNode | null;
  fileSummaries: Record<string, FileSummary>;
  recent: ProjectMeta[];
  loading: boolean;
  loadError: string | null;

  loadFromGithub: (url: string) => Promise<void>;
  loadFromZip: (zipPath: string) => Promise<void>;
  loadFromLocal: (dirPath: string) => Promise<void>;
  openCached: (projectId: string) => Promise<void>;
  closeProject: () => void;
  refreshTree: () => Promise<void>;
  refreshRecent: () => Promise<void>;
}

export const createProjectSlice: StateCreator<
  AppStore,
  [["zustand/subscribeWithSelector", never], ["zustand/immer", never]],
  [],
  ProjectSlice
> = (set, _get) => {
  async function bootstrap(projectId: string) {
    const meta = await invoke<ProjectMeta>("open_cached_project", {
      projectId,
    });
    const tree = await invoke<FileTreeNode>("list_file_tree", { projectId });
    const summaries = await invoke<FileSummary[]>("get_all_file_summaries", {
      projectId,
    });
    set((s) => {
      s.currentProjectId = projectId;
      s.meta = meta;
      s.fileTree = tree;
      s.fileSummaries = Object.fromEntries(
        summaries.map((sum) => [sum.path, sum])
      );
      s.loading = false;
      s.loadError = null;
    });
  }

  return {
    currentProjectId: null,
    meta: null,
    fileTree: null,
    fileSummaries: {},
    recent: [],
    loading: false,
    loadError: null,

    loadFromGithub: async (url) => {
      set((s) => {
        s.loading = true;
        s.loadError = null;
      });
      try {
        const projectId = await invoke<string>("load_from_github", {
          url,
          branch: null,
        });
        await bootstrap(projectId);
      } catch (e) {
        set((s) => {
          s.loading = false;
          s.loadError = String(e);
        });
        throw e;
      }
    },

    loadFromZip: async (zipPath) => {
      set((s) => {
        s.loading = true;
        s.loadError = null;
      });
      try {
        const projectId = await invoke<string>("load_from_zip", { zipPath });
        await bootstrap(projectId);
      } catch (e) {
        set((s) => {
          s.loading = false;
          s.loadError = String(e);
        });
        throw e;
      }
    },

    loadFromLocal: async (dirPath) => {
      set((s) => {
        s.loading = true;
        s.loadError = null;
      });
      try {
        const projectId = await invoke<string>("load_from_local_dir", {
          dirPath,
        });
        await bootstrap(projectId);
      } catch (e) {
        set((s) => {
          s.loading = false;
          s.loadError = String(e);
        });
        throw e;
      }
    },

    openCached: async (projectId) => {
      set((s) => {
        s.loading = true;
        s.loadError = null;
      });
      try {
        await bootstrap(projectId);
      } catch (e) {
        set((s) => {
          s.loading = false;
          s.loadError = String(e);
        });
        throw e;
      }
    },

    closeProject: () =>
      set((s) => {
        s.currentProjectId = null;
        s.meta = null;
        s.fileTree = null;
        s.fileSummaries = {};
      }),

    refreshTree: async () => {
      const id = _get().currentProjectId;
      if (!id) return;
      const tree = await invoke<FileTreeNode>("list_file_tree", {
        projectId: id,
      });
      set((s) => {
        s.fileTree = tree;
      });
    },

    refreshRecent: async () => {
      try {
        const recent = await invoke<ProjectMeta[]>("list_recent_projects");
        set((s) => {
          s.recent = recent;
        });
      } catch (e) {
        console.error("list_recent_projects failed", e);
      }
    },
  };
};
