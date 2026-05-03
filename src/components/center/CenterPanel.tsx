import * as Tabs from "@radix-ui/react-tabs";
import { useStore } from "@/store";
import type { CenterTab } from "@/store/uiSlice";
import ProjectSummaryTab from "./tabs/ProjectSummaryTab";
import LearningPathTab from "./tabs/LearningPathTab";
import FileAnalysisTab from "./tabs/FileAnalysisTab";
import ChatTab from "./tabs/ChatTab";
import DependencyGraphTab from "./tabs/DependencyGraphTab";
import SearchTab from "./tabs/SearchTab";

const TAB_LABELS: Record<CenterTab, string> = {
  summary: "项目概览",
  learning: "学习路径",
  file: "文件解析",
  chat: "对话追问",
  graph: "依赖图",
  search: "搜索",
};

export default function CenterPanel() {
  const activeTab = useStore((s) => s.activeTab);
  const setActiveTab = useStore((s) => s.setActiveTab);

  return (
    <Tabs.Root
      value={activeTab}
      onValueChange={(v) => setActiveTab(v as CenterTab)}
      className="h-full flex flex-col"
    >
      <Tabs.List className="flex border-b border-border-subtle bg-bg-secondary">
        {(Object.keys(TAB_LABELS) as CenterTab[]).map((k) => (
          <Tabs.Trigger
            key={k}
            value={k}
            className="px-3 py-2 text-xs text-fg-muted data-[state=active]:text-fg-primary data-[state=active]:border-b-2 data-[state=active]:border-accent"
          >
            {TAB_LABELS[k]}
          </Tabs.Trigger>
        ))}
      </Tabs.List>
      <div className="flex-1 min-h-0 overflow-auto">
        <Tabs.Content value="summary" className="h-full">
          <ProjectSummaryTab />
        </Tabs.Content>
        <Tabs.Content value="learning" className="h-full">
          <LearningPathTab />
        </Tabs.Content>
        <Tabs.Content value="file" className="h-full">
          <FileAnalysisTab />
        </Tabs.Content>
        <Tabs.Content value="chat" className="h-full">
          <ChatTab />
        </Tabs.Content>
        <Tabs.Content value="graph" className="h-full">
          <DependencyGraphTab />
        </Tabs.Content>
        <Tabs.Content value="search" className="h-full">
          <SearchTab />
        </Tabs.Content>
      </div>
    </Tabs.Root>
  );
}
