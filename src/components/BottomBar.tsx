import { useEffect, useRef } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  FolderOutput,
  Hammer,
  Loader2,
  Play,
  Terminal,
  Trash2,
  X,
  AlertCircle,
} from "lucide-react";
import { useProjectStore } from "@/store/useProjectStore";
import {
  browseOutputExePath,
  buildExeAction,
  openInExplorerAction,
  startTestRunAction,
  stopTestRunAction,
} from "@/lib/tauriApi";
import { cn, formatBytes } from "@/lib/utils";
import { Badge, Button } from "./ui/primitives";

export function BottomBar() {
  const {
    project,
    building,
    testRunning,
    buildLogOpen,
    setBuildLogOpen,
    buildLogs,
    clearBuildLogs,
    lastBuildOutput,
    toast,
    dismissToast,
    setActiveSection,
  } = useProjectStore();

  const logEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (buildLogOpen) {
      logEndRef.current?.scrollIntoView({ behavior: "smooth" });
    }
  }, [buildLogs, buildLogOpen]);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => dismissToast(), 8000);
    return () => clearTimeout(timer);
  }, [toast, dismissToast]);

  const archLabel =
    project.architecture === "x64"
      ? "x64"
      : project.architecture === "x86"
        ? "x86"
        : "ARM64";
  const modeLabel = project.executionMode === "gui" ? "GUI" : "Console";
  const assetsCount = project.embeddedFiles.length;
  const sigLabel = project.signingEnabled ? "Signed" : "Unsigned";
  const outputDisplay =
    project.outputPath || `${project.name || "app"}.exe (choose path)`;

  return (
    <div className="shrink-0 relative">
      {/* Floating Toast */}
      {toast && (
        <div
          className={cn(
            "absolute right-4 bottom-14 z-50 w-96 max-w-[calc(100vw-2rem)] rounded-lg border p-3.5 shadow-xl backdrop-blur-md transition-all",
            toast.kind === "success" &&
              "bg-white/95 dark:bg-zinc-900/95 border-emerald-500/40",
            toast.kind === "error" &&
              "bg-white/95 dark:bg-zinc-900/95 border-red-500/40",
            toast.kind === "info" &&
              "bg-white/95 dark:bg-zinc-900/95 border-blue-500/40"
          )}
        >
          <div className="flex items-start gap-2.5">
            {toast.kind === "success" ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0 mt-0.5" />
            ) : toast.kind === "error" ? (
              <AlertCircle className="w-4 h-4 text-red-500 shrink-0 mt-0.5" />
            ) : (
              <Terminal className="w-4 h-4 text-blue-500 shrink-0 mt-0.5" />
            )}
            <div className="min-w-0 flex-1">
              <div className="text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                {toast.title}
              </div>
              {toast.description && (
                <div className="text-[11px] text-zinc-500 dark:text-zinc-400 mt-0.5 break-all">
                  {toast.description}
                </div>
              )}
              {toast.explorerPath && (
                <button
                  type="button"
                  onClick={() => openInExplorerAction(toast.explorerPath!)}
                  className="mt-2 inline-flex items-center gap-1 text-[11px] font-medium text-blue-600 dark:text-blue-400 hover:underline cursor-pointer"
                >
                  <ExternalLink className="w-3 h-3" />
                  Open in Explorer
                </button>
              )}
            </div>
            <button
              type="button"
              onClick={dismissToast}
              className="text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Collapsible Build Log Drawer */}
      {buildLogOpen && (
        <div className="h-44 border-t border-zinc-200 dark:border-zinc-800 bg-zinc-950 text-zinc-200 flex flex-col">
          <div className="h-8 px-3 border-b border-zinc-800/80 flex items-center justify-between text-[11px]">
            <div className="flex items-center gap-2">
              <Terminal className="w-3.5 h-3.5 text-blue-400" />
              <span className="font-medium text-zinc-200">Build Log</span>
              {lastBuildOutput && (
                <span className="text-zinc-400 font-mono">
                  ({formatBytes(lastBuildOutput.final_exe_size)} •{" "}
                  {lastBuildOutput.elapsed_ms} ms)
                </span>
              )}
            </div>
            <div className="flex items-center gap-2">
              {lastBuildOutput && (
                <button
                  type="button"
                  onClick={() =>
                    openInExplorerAction(lastBuildOutput.output_path)
                  }
                  className="text-blue-400 hover:text-blue-300 inline-flex items-center gap-1 cursor-pointer"
                >
                  <ExternalLink className="w-3 h-3" />
                  Reveal EXE
                </button>
              )}
              <button
                type="button"
                onClick={clearBuildLogs}
                className="text-zinc-400 hover:text-zinc-200 inline-flex items-center gap-1 cursor-pointer"
              >
                <Trash2 className="w-3 h-3" />
                Clear
              </button>
              <button
                type="button"
                onClick={() => setBuildLogOpen(false)}
                className="text-zinc-400 hover:text-zinc-200 cursor-pointer"
              >
                <ChevronDown className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
          <div className="flex-1 overflow-y-auto p-2.5 font-mono text-[11px] space-y-1 select-text">
            {buildLogs.length === 0 ? (
              <div className="text-zinc-500">
                No build logs yet. Click Build EXE (Ctrl+B) to compile.
              </div>
            ) : (
              buildLogs.map((entry) => (
                <div key={entry.id} className="flex gap-2 leading-relaxed">
                  <span className="text-zinc-500 shrink-0">
                    [{entry.timestamp}]
                  </span>
                  <span
                    className={cn(
                      entry.level === "error" && "text-red-400",
                      entry.level === "success" && "text-emerald-400",
                      entry.level === "info" && "text-zinc-300"
                    )}
                  >
                    {entry.message}
                  </span>
                </div>
              ))
            )}
            <div ref={logEndRef} />
          </div>
        </div>
      )}

      {/* Persistent Status & Build Bar */}
      <footer className="h-12 px-3.5 border-t border-zinc-200 dark:border-zinc-800/90 bg-zinc-50/90 dark:bg-zinc-950/90 backdrop-blur-md flex items-center justify-between gap-3">
        {/* Left: Live summary pills */}
        <div className="flex items-center gap-1.5 overflow-x-auto min-w-0">
          <button
            type="button"
            onClick={() => setActiveSection("application")}
            className="cursor-pointer"
          >
            <Badge>{archLabel}</Badge>
          </button>
          <button
            type="button"
            onClick={() => setActiveSection("application")}
            className="cursor-pointer"
          >
            <Badge variant="accent">{modeLabel}</Badge>
          </button>
          <button
            type="button"
            onClick={() => setActiveSection("application")}
            className="cursor-pointer hidden sm:inline-flex"
          >
            <Badge>Zstd {project.compressionLevel}</Badge>
          </button>
          <button
            type="button"
            onClick={() => setActiveSection("files")}
            className="cursor-pointer"
          >
            <Badge>
              {assetsCount} {assetsCount === 1 ? "Asset" : "Assets"}
            </Badge>
          </button>
          <button
            type="button"
            onClick={() => setActiveSection("security")}
            className="cursor-pointer"
          >
            <Badge variant={project.signingEnabled ? "success" : "neutral"}>
              {sigLabel}
            </Badge>
          </button>
        </div>

        {/* Right: Output selector + Test Run + Build EXE + Build Log */}
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={() => browseOutputExePath()}
            title={project.outputPath || "Select output .exe path"}
            className="hidden lg:inline-flex items-center gap-1.5 h-8 px-2.5 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 text-[11px] text-zinc-600 dark:text-zinc-300 hover:border-zinc-300 dark:hover:border-zinc-700 max-w-[220px] cursor-pointer"
          >
            <FolderOutput className="w-3.5 h-3.5 text-zinc-400 shrink-0" />
            <span className="truncate font-mono">{outputDisplay}</span>
          </button>

          <Button
            variant="secondary"
            onClick={() =>
              testRunning ? stopTestRunAction() : startTestRunAction()
            }
          >
            <Play className="w-3.5 h-3.5 text-emerald-500" />
            <span>{testRunning ? "Stop Run" : "Test Run"}</span>
          </Button>

          <Button
            variant="default"
            disabled={building}
            onClick={() => buildExeAction()}
          >
            {building ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Hammer className="w-3.5 h-3.5" />
            )}
            <span>{building ? "Building..." : "Build EXE"}</span>
          </Button>

          <Button
            variant="ghost"
            size="sm"
            onClick={() => setBuildLogOpen(!buildLogOpen)}
            title="Toggle Build Log"
          >
            <Terminal className="w-3.5 h-3.5" />
            <span className="hidden sm:inline">Log</span>
            {buildLogOpen ? (
              <ChevronDown className="w-3 h-3" />
            ) : (
              <ChevronUp className="w-3 h-3" />
            )}
          </Button>
        </div>
      </footer>
    </div>
  );
}
