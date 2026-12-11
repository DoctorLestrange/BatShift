import { useEffect, useState } from "react";
import { Check, Copy, ExternalLink, Github, X } from "lucide-react";
import batshiftLogo from "@res/batshift_icon.svg";
import { useProjectStore } from "@/store/useProjectStore";
import { openExternalUrl } from "@/lib/tauriApi";
import { Badge, Button } from "./ui/primitives";

const GITHUB_URL = "https://github.com/DoctorLestrange/";

export function AboutDialog() {
  const { aboutOpen, setAboutOpen, appInfo } = useProjectStore();
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!aboutOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setAboutOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [aboutOpen, setAboutOpen]);

  if (!aboutOpen) return null;

  const version = appInfo?.version || "0.1.0";

  const copyUrl = async () => {
    try {
      await navigator.clipboard.writeText(GITHUB_URL);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // ignore clipboard restrictions
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-xs p-4"
      onClick={() => setAboutOpen(false)}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-batshift-title"
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-md rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 shadow-2xl overflow-hidden"
      >
        {/* Header */}
        <div className="px-5 py-3.5 border-b border-zinc-200 dark:border-zinc-800 flex items-center justify-between">
          <span
            id="about-batshift-title"
            className="text-xs font-semibold tracking-wide uppercase text-zinc-500 dark:text-zinc-400"
          >
            About BatShift
          </span>
          <button
            type="button"
            onClick={() => setAboutOpen(false)}
            aria-label="Close About dialog"
            className="h-7 w-7 inline-flex items-center justify-center rounded-md text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-100 hover:bg-zinc-100 dark:hover:bg-zinc-800 transition-colors cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-6 space-y-5">
          <div className="flex items-center gap-4">
            <img
              src={batshiftLogo}
              alt="BatShift Logo"
              className="w-16 h-16 rounded-xl shadow-md shrink-0 object-contain"
            />
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h2 className="text-lg font-bold tracking-tight text-zinc-900 dark:text-zinc-50">
                  BatShift
                </h2>
                <Badge variant="accent">v{version}</Badge>
              </div>
              <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-0.5">
                Windows Batch & PowerShell to EXE Compiler
              </p>
            </div>
          </div>

          <p className="text-xs leading-relaxed text-zinc-600 dark:text-zinc-300">
            BatShift compiles Windows Batch (<code>.bat</code>,{" "}
            <code>.cmd</code>) and PowerShell (<code>.ps1</code>) scripts,
            embedded assets, multi-resolution icons, UAC manifests, and
            Authenticode signatures into fast, self-contained, zero-dependency
            Windows executables.
          </p>

          <div className="rounded-lg border border-zinc-200 dark:border-zinc-800 bg-zinc-50/80 dark:bg-zinc-950/60 divide-y divide-zinc-200/80 dark:divide-zinc-800/80 text-xs">
            <div className="px-3.5 py-2.5 flex items-center justify-between">
              <span className="text-zinc-500 dark:text-zinc-400">
                Program Name
              </span>
              <span className="font-medium text-zinc-900 dark:text-zinc-100">
                BatShift
              </span>
            </div>
            <div className="px-3.5 py-2.5 flex items-center justify-between">
              <span className="text-zinc-500 dark:text-zinc-400">Version</span>
              <span className="font-mono font-medium text-zinc-900 dark:text-zinc-100">
                v{version}
              </span>
            </div>
            <div className="px-3.5 py-2.5 flex items-center justify-between">
              <span className="text-zinc-500 dark:text-zinc-400">
                Developer
              </span>
              <span className="font-medium text-zinc-900 dark:text-zinc-100">
                DoctorLestrange
              </span>
            </div>
            <div className="px-3.5 py-2.5 flex items-center justify-between gap-2">
              <span className="text-zinc-500 dark:text-zinc-400 shrink-0">
                GitHub
              </span>
              <div className="flex items-center gap-1.5 min-w-0">
                <button
                  type="button"
                  onClick={() => openExternalUrl(GITHUB_URL)}
                  className="inline-flex items-center gap-1 font-mono text-[11px] text-blue-600 dark:text-blue-400 hover:underline truncate cursor-pointer"
                  title={GITHUB_URL}
                >
                  <Github className="w-3.5 h-3.5 shrink-0" />
                  <span className="truncate">github.com/DoctorLestrange</span>
                  <ExternalLink className="w-3 h-3 shrink-0" />
                </button>
                <button
                  type="button"
                  onClick={copyUrl}
                  title="Copy GitHub URL"
                  className="p-1 rounded text-zinc-400 hover:text-zinc-700 dark:hover:text-zinc-200 cursor-pointer"
                >
                  {copied ? (
                    <Check className="w-3.5 h-3.5 text-emerald-500" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                </button>
              </div>
            </div>
          </div>
        </div>

        {/* Footer */}
        <div className="px-5 py-3 border-t border-zinc-200 dark:border-zinc-800 bg-zinc-50/70 dark:bg-zinc-950/50 flex items-center justify-between">
          <span className="text-[11px] text-zinc-500 dark:text-zinc-400">
            MIT License • Built with Rust & Tauri v2
          </span>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              onClick={() => openExternalUrl(GITHUB_URL)}
            >
              <Github className="w-3.5 h-3.5" />
              <span>Visit GitHub</span>
            </Button>
            <Button
              variant="default"
              size="sm"
              onClick={() => setAboutOpen(false)}
            >
              Close
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
