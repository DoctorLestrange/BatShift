import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { initMonaco } from "@/lib/monacoSetup";
import {
  buildExeAction,
  fetchAppInfo,
  saveProjectAction,
  startTestRunAction,
} from "@/lib/tauriApi";
import { useProjectStore } from "@/store/useProjectStore";
import { Titlebar } from "./components/Titlebar";
import { Sidebar } from "./components/Sidebar";
import { BottomBar } from "./components/BottomBar";
import { AboutDialog } from "./components/AboutDialog";
import { EditorSection } from "./components/sections/EditorSection";
import { ApplicationSection } from "./components/sections/ApplicationSection";
import { EmbeddedFilesSection } from "./components/sections/EmbeddedFilesSection";
import { IdentitySection } from "./components/sections/IdentitySection";
import { SecuritySection } from "./components/sections/SecuritySection";

initMonaco();

export function App() {
  const {
    activeSection,
    theme,
    appInfo,
    setAppInfo,
    appendBuildLog,
    appendTestLine,
    setTestRunning,
    setTestExitCode,
  } = useProjectStore();

  // Sync dark/light class on root element
  useEffect(() => {
    const root = document.documentElement;
    if (theme === "dark") {
      root.classList.add("dark");
    } else {
      root.classList.remove("dark");
    }
  }, [theme]);

  // Fetch initial backend metadata
  useEffect(() => {
    fetchAppInfo()
      .then((info) => setAppInfo(info))
      .catch(() => {});
  }, [setAppInfo]);

  // Subscribe to Tauri streaming events (StrictMode-safe cleanup)
  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    const register = <T,>(
      eventName: string,
      handler: (payload: T) => void
    ) => {
      listen<T>(eventName, (ev) => handler(ev.payload)).then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisteners.push(fn);
        }
      });
    };

    register<{ level: "info" | "success" | "error"; message: string }>(
      "build-log",
      (payload) => appendBuildLog(payload.level, payload.message)
    );

    register<{ stream: "stdout" | "stderr"; line: string }>(
      "test-run-output",
      (payload) => appendTestLine(payload.stream, payload.line)
    );

    register<{ exitCode: number; error: string | null }>(
      "test-run-exit",
      (payload) => {
        if (payload.error) {
          appendTestLine("stderr", `Error: ${payload.error}`);
        }
        appendTestLine(
          "system",
          `> Process exited with code ${payload.exitCode}`
        );
        setTestExitCode(payload.exitCode);
        setTestRunning(false);
      }
    );

    return () => {
      cancelled = true;
      for (const fn of unlisteners) fn();
    };
  }, [appendBuildLog, appendTestLine, setTestExitCode, setTestRunning]);

  // Global keyboard shortcuts: Ctrl+S (Save), Ctrl+B (Build), F5 (Test Run)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        saveProjectAction(e.shiftKey);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        buildExeAction();
      } else if (e.key === "F5") {
        e.preventDefault();
        startTestRunAction();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);

  const micaBg =
    appInfo?.micaApplied && theme === "dark"
      ? "bg-zinc-950/82"
      : theme === "dark"
        ? "bg-zinc-950"
        : "bg-zinc-50";

  return (
    <div
      className={`h-screen w-screen flex flex-col overflow-hidden text-zinc-900 dark:text-zinc-100 ${micaBg}`}
    >
      <Titlebar />

      <div className="flex-1 flex min-h-0">
        <Sidebar />

        <main className="flex-1 min-w-0 min-h-0 bg-white/70 dark:bg-zinc-900/45">
          {activeSection === "editor" && <EditorSection />}
          {activeSection === "application" && <ApplicationSection />}
          {activeSection === "files" && <EmbeddedFilesSection />}
          {activeSection === "identity" && <IdentitySection />}
          {activeSection === "security" && <SecuritySection />}
        </main>
      </div>

      <BottomBar />
      <AboutDialog />
    </div>
  );
}

export default App;
