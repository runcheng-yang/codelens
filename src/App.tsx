import { useEffect } from "react";
import { useStore } from "@/store";
import WelcomeScreen from "@/components/welcome/WelcomeScreen";
import LLMSetupDialog from "@/components/welcome/LLMSetupDialog";
import Workspace from "@/components/workspace/Workspace";

export default function App() {
  const currentProjectId = useStore((s) => s.currentProjectId);
  const apiKeyConfigured = useStore((s) => s.apiKeyConfigured);
  const showLLMDialog = useStore((s) => s.showLLMDialog);
  const setShowLLMDialog = useStore((s) => s.setShowLLMDialog);
  const loadSettings = useStore((s) => s.loadSettings);

  useEffect(() => {
    loadSettings();
  }, [loadSettings]);

  // Auto-open LLM dialog on first run when key not configured
  useEffect(() => {
    if (apiKeyConfigured === false) {
      setShowLLMDialog(true);
    }
  }, [apiKeyConfigured, setShowLLMDialog]);

  return (
    <div className="h-full w-full flex flex-col">
      {currentProjectId ? <Workspace /> : <WelcomeScreen />}
      {showLLMDialog && <LLMSetupDialog />}
    </div>
  );
}
