import type { StateCreator } from "zustand";
import type { AppStore } from "./index";
import { invoke } from "@tauri-apps/api/core";

export interface ProjectSummary {
  name: string;
  purpose: string;
  techStack: string[];
  architectureMd: string;
  entryPoints: string[];
  modules: Array<{ name: string; role: string; files: string[] }>;
  howToRun?: string;
}

export interface FileAnalysis {
  path: string;
  contentMd: string; // streaming markdown
  done: boolean;
}

export interface GraphNode {
  id: string; // file rel_path
  label: string;
  inDegree: number;
  outDegree: number;
  lang?: string;
  oneLiner?: string;
}

export interface GraphEdge {
  from: string;
  to: string;
  kind: string;
}

export interface DepGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface LearningStep {
  order: number;
  file: string;
  why: string;
  prerequisites: string[];
}

export interface LearningPath {
  steps: LearningStep[];
}

export interface PipelineProgress {
  totalFiles: number;
  summarized: number;
  stage: string;
}

export type AnalysisStatus = "idle" | "running" | "done" | "error";

export interface AnalysisSlice {
  projectSummary: ProjectSummary | null;
  fileAnalyses: Record<string, FileAnalysis>;
  depGraph: DepGraph | null;
  learningPath: LearningPath | null;
  analysisStatus: AnalysisStatus;
  pipelineProgress: PipelineProgress;

  setProjectSummary: (s: ProjectSummary | null) => void;
  refreshProjectSummary: (projectId: string) => Promise<void>;
  setDepGraph: (g: DepGraph | null) => void;
  setLearningPath: (p: LearningPath | null) => void;
  setAnalysisStatus: (s: AnalysisStatus) => void;
  setPipelineProgress: (p: Partial<PipelineProgress>) => void;
  appendFileAnalysisChunk: (path: string, chunk: string) => void;
  finishFileAnalysis: (path: string) => void;
  resetFileAnalysis: (path: string) => void;
}

export const createAnalysisSlice: StateCreator<
  AppStore,
  [["zustand/subscribeWithSelector", never], ["zustand/immer", never]],
  [],
  AnalysisSlice
> = (set) => ({
  projectSummary: null,
  fileAnalyses: {},
  depGraph: null,
  learningPath: null,
  analysisStatus: "idle",
  pipelineProgress: { totalFiles: 0, summarized: 0, stage: "idle" },

  setProjectSummary: (sum) =>
    set((s) => {
      s.projectSummary = sum;
    }),
  refreshProjectSummary: async (projectId) => {
    const result = await invoke<ProjectSummary | null>(
      "get_project_summary",
      { projectId },
    );
    if (result) {
      set((s) => {
        s.projectSummary = result;
      });
    }
  },
  setDepGraph: (g) =>
    set((s) => {
      s.depGraph = g;
    }),
  setLearningPath: (p) =>
    set((s) => {
      s.learningPath = p;
    }),
  setAnalysisStatus: (status) =>
    set((s) => {
      s.analysisStatus = status;
    }),
  setPipelineProgress: (p) =>
    set((s) => {
      Object.assign(s.pipelineProgress, p);
    }),
  appendFileAnalysisChunk: (path, chunk) =>
    set((s) => {
      const cur = s.fileAnalyses[path];
      if (!cur) {
        s.fileAnalyses[path] = { path, contentMd: chunk, done: false };
      } else {
        cur.contentMd += chunk;
      }
    }),
  finishFileAnalysis: (path) =>
    set((s) => {
      const cur = s.fileAnalyses[path];
      if (cur) cur.done = true;
    }),
  resetFileAnalysis: (path) =>
    set((s) => {
      s.fileAnalyses[path] = { path, contentMd: "", done: false };
    }),
});
