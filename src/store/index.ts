import { create } from "zustand";
import { subscribeWithSelector } from "zustand/middleware";
import { immer } from "zustand/middleware/immer";

import {
  type SettingsSlice,
  createSettingsSlice,
} from "./settingsSlice";
import { type ProjectSlice, createProjectSlice } from "./projectSlice";
import { type UiSlice, createUiSlice } from "./uiSlice";
import { type AnalysisSlice, createAnalysisSlice } from "./analysisSlice";
import { type ChatSlice, createChatSlice } from "./chatSlice";
import { type SearchSlice, createSearchSlice } from "./searchSlice";

export type AppStore = SettingsSlice &
  ProjectSlice &
  UiSlice &
  AnalysisSlice &
  ChatSlice &
  SearchSlice;

export const useStore = create<AppStore>()(
  subscribeWithSelector(
    immer((set, get, store) => ({
      ...createSettingsSlice(set, get, store),
      ...createProjectSlice(set, get, store),
      ...createUiSlice(set, get, store),
      ...createAnalysisSlice(set, get, store),
      ...createChatSlice(set, get, store),
      ...createSearchSlice(set, get, store),
    }))
  )
);
