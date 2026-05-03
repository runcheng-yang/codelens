import type { StateCreator } from "zustand";
import type { AppStore } from "./index";

export type SearchMode = "lexical" | "semantic";
export type IndexStatus = "missing" | "building" | "ready";

export interface SearchHit {
  path: string;
  score: number;
  snippet: string;
  symbols?: string[];
}

export interface SearchSlice {
  indexStatus: IndexStatus;
  query: string;
  mode: SearchMode;
  results: SearchHit[];
  isSearching: boolean;

  setIndexStatus: (s: IndexStatus) => void;
  setQuery: (q: string) => void;
  setMode: (m: SearchMode) => void;
  setResults: (hits: SearchHit[]) => void;
  setSearching: (b: boolean) => void;
}

export const createSearchSlice: StateCreator<
  AppStore,
  [["zustand/subscribeWithSelector", never], ["zustand/immer", never]],
  [],
  SearchSlice
> = (set) => ({
  indexStatus: "missing",
  query: "",
  mode: "lexical",
  results: [],
  isSearching: false,

  setIndexStatus: (st) =>
    set((s) => {
      s.indexStatus = st;
    }),
  setQuery: (q) =>
    set((s) => {
      s.query = q;
    }),
  setMode: (m) =>
    set((s) => {
      s.mode = m;
    }),
  setResults: (hits) =>
    set((s) => {
      s.results = hits;
    }),
  setSearching: (b) =>
    set((s) => {
      s.isSearching = b;
    }),
});
