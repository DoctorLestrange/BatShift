import { getCurrentWindow } from "@tauri-apps/api/window";
import { FilePlus2, Info, Minus, Moon, Square, Sun, X } from "lucide-react";
import batshiftLogo from "@res/batshift_icon.svg";
import { useProjectStore } from "@/store/useProjectStore";
import { cn } from "@/lib/utils";

export function Titlebar() {
  const {
    theme,
    toggleTheme,
    projectFilePath,
    project,
    dirty,
    newProject,
    setAboutOpen,
  } = useProjectStore();

  const fileName = projectFilePath
    ? projectFilePath.split(/[/\\]/).pop()
    : `${project.name || "New Project"} (unsaved)`;

  const appWindow = getCurrentWindow();

  return (
    <header
      data-tauri-drag-region
      className="h-9 shrink-0 flex items-center justify-between px-3 border-b border-zinc-200 dark:border-zinc-800/90 bg-zinc-50/90 dark:bg-zinc-950/85 backdrop-blur-md"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5 min-w-0">
        <img
          src={batshiftLogo}
          alt=""
          className="w-4 h-4 rounded-xs shrink-0 pointer-events-none"
        />
        <span className="text-[11px] font-semibold tracking-wide text-zinc-500 dark:text-zinc-400 uppercase">
          BatShift
        </span>
        <span className="text-zinc-300 dark:text-zinc-700">/</span>
        <div
          data-tauri-drag-region
          className="flex items-center gap-1.5 text-xs font-medium text-zinc-800 dark:text-zinc-200 truncate"
        >
          <span className="truncate">{fileName}</span>
          {dirty && (
            <span
              className="h-1.5 w-1.5 rounded-full bg-blue-500 shrink-0"
              title="Unsaved changes"
            />
          )}
        </div>
      </div>

      <div
        className="flex items-center gap-1"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="hidden md:flex items-center gap-2 mr-2 text-[10px] text-zinc-400 dark:text-zinc-500">
          <span className="px-1.5 py-0.5 rounded border border-zinc-200 dark:border-zinc-800 bg-zinc-100/70 dark:bg-zinc-900/70">
            Ctrl+S Save
          </span>
          <span className="px-1.5 py-0.5 rounded border border-zinc-200 dark:border-zinc-800 bg-zinc-100/70 dark:bg-zinc-900/70">
            F5 Run
          </span>
          <span className="px-1.5 py-0.5 rounded border border-zinc-200 dark:border-zinc-800 bg-zinc-100/70 dark:bg-zinc-900/70">
            Ctrl+B Build
          </span>
        </div>

        <button
          type="button"
          onClick={newProject}
          title="New Project"
          className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 hover:bg-zinc-200/70 dark:hover:bg-zinc-800/70 transition-colors cursor-pointer"
        >
          <FilePlus2 className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onClick={() => setAboutOpen(true)}
          title="About BatShift"
          aria-label="About BatShift"
          className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 hover:bg-zinc-200/70 dark:hover:bg-zinc-800/70 transition-colors cursor-pointer"
        >
          <Info className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onClick={toggleTheme}
          title={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
          className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 hover:bg-zinc-200/70 dark:hover:bg-zinc-800/70 transition-colors cursor-pointer"
        >
          {theme === "dark" ? (
            <Sun className="w-3.5 h-3.5" />
          ) : (
            <Moon className="w-3.5 h-3.5" />
          )}
        </button>

        <div className="w-px h-4 bg-zinc-200 dark:bg-zinc-800 mx-1" />

        <button
          type="button"
          onClick={() => appWindow.minimize()}
          aria-label="Minimize"
          className="h-7 w-8 inline-flex items-center justify-center rounded-md text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 hover:bg-zinc-200/70 dark:hover:bg-zinc-800/70 transition-colors cursor-pointer"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={() => appWindow.toggleMaximize()}
          aria-label="Maximize"
          className="h-7 w-8 inline-flex items-center justify-center rounded-md text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 hover:bg-zinc-200/70 dark:hover:bg-zinc-800/70 transition-colors cursor-pointer"
        >
          <Square className="w-3 h-3" />
        </button>
        <button
          type="button"
          onClick={() => appWindow.close()}
          aria-label="Close"
          className={cn(
            "h-7 w-8 inline-flex items-center justify-center rounded-md text-zinc-500 dark:text-zinc-400 hover:bg-red-600 hover:text-white transition-colors cursor-pointer"
          )}
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
