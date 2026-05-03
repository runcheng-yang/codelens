import type { StateCreator } from "zustand";
import type { AppStore } from "./index";

export type ChatRole = "user" | "assistant" | "system";

export interface ChatMessage {
  id: string;
  role: ChatRole;
  content: string;
  citedFiles?: string[];
  createdAt: number;
}

export interface ChatSlice {
  conversations: Record<string, ChatMessage[]>;
  currentConversationId: string | null;
  pendingResponse: boolean;
  attachedFiles: string[];

  startNewConversation: (id: string) => void;
  setCurrentConversation: (id: string | null) => void;
  appendMessage: (id: string, msg: ChatMessage) => void;
  appendChunkToLast: (id: string, chunk: string) => void;
  setPending: (pending: boolean) => void;
  pinFile: (path: string) => void;
  unpinFile: (path: string) => void;
  clearPinned: () => void;
}

export const createChatSlice: StateCreator<
  AppStore,
  [["zustand/subscribeWithSelector", never], ["zustand/immer", never]],
  [],
  ChatSlice
> = (set) => ({
  conversations: {},
  currentConversationId: null,
  pendingResponse: false,
  attachedFiles: [],

  startNewConversation: (id) =>
    set((s) => {
      s.conversations[id] = [];
      s.currentConversationId = id;
    }),
  setCurrentConversation: (id) =>
    set((s) => {
      s.currentConversationId = id;
    }),
  appendMessage: (id, msg) =>
    set((s) => {
      if (!s.conversations[id]) s.conversations[id] = [];
      s.conversations[id].push(msg);
    }),
  appendChunkToLast: (id, chunk) =>
    set((s) => {
      const list = s.conversations[id];
      if (!list || list.length === 0) return;
      list[list.length - 1].content += chunk;
    }),
  setPending: (p) =>
    set((s) => {
      s.pendingResponse = p;
    }),
  pinFile: (path) =>
    set((s) => {
      if (!s.attachedFiles.includes(path)) s.attachedFiles.push(path);
    }),
  unpinFile: (path) =>
    set((s) => {
      s.attachedFiles = s.attachedFiles.filter((p) => p !== path);
    }),
  clearPinned: () =>
    set((s) => {
      s.attachedFiles = [];
    }),
});
