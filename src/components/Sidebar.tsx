import {
  Code2,
  FolderOpen,
  FolderPlus,
  Image as ImageIcon,
  Info,
  Save,
  Settings2,
  ShieldCheck,
} from "lucide-react";
import batshiftLogo from "@res/batshift_icon.svg";
import { useProjectStore } from "@/store/useProjectStore";
import { openProjectDialog, saveProjectAction } from "@/lib/tauriApi";
import { cn } from "@/lib/utils";
import type { NavSection } from "@/types/batshift";
import { Badge, Button } from "./ui/primitives";

export function Sidebar() {
  const {
    activeSection,
    setActiveSection,
    project,
    projectFilePath,
    dirty,
    setAboutOpen,
    appInfo,
  } = useProjectStore();

  const projectDisplay = projectFilePath
    ? projectFilePath.split(/[/\\]/).pop() || project.name
    : project.name || "New Project";

  const navItems: {
    id: NavSection;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
    badge?: string;
    badgeVariant?: "neutral" | "accent" | "success" | "warning";
  }[] = [
    {
      id: "editor",
      label: "Editor",
      icon: Code2,
      badge: project.scriptType === "power_shell" ? "PS1" : "BAT",
      badgeVariant: "accent",
    },
    {
      id: "application",
      label: "Application",
      icon: Settings2,
      badge: project.executionMode === "gui" ? "GUI" : "CLI",
    },
    {
      id: "files",
      label: "Embedded Files",
      icon: FolderPlus,
      badge:
        project.embeddedFiles.length > 0
          ? String(project.embeddedFiles.length)
          : undefined,
      badgeVariant: "accent",
    },
    {
      id: "identity",
      label: "Identity & Icon",
      icon: ImageIcon,
      badge: project.fileVersion || "1.0.0.0",
    },
    {
      id: "security",
      label: "Security & Signing",
      icon: ShieldCheck,
      badge:
        project.signingEnabled
          ? "Signed"
          : project.encryptionMode !== "none"
            ? "AES"
            : undefined,
      badgeVariant: project.signingEnabled ? "success" : "warning",
    },
  ];

  return (
    <aside className="w-[220px] shrink-0 border-r border-zinc-200 dark:border-zinc-800/90 bg-zinc-50/75 dark:bg-zinc-950/70 flex flex-col justify-between">
      <div>
        {/* Brand & Project Header */}
        <div className="p-3.5 border-b border-zinc-200/80 dark:border-zinc-800/80">
          <div className="flex items-center gap-2.5">
            <img
              src={batshiftLogo}
              alt="BatShift"
              className="w-8 h-8 rounded-lg shrink-0 shadow-xs object-contain"
            />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                <span className="text-xs font-semibold text-zinc-900 dark:text-zinc-100 truncate">
                  BatShift
                </span>
                <span className="text-[10px] text-zinc-400 dark:text-zinc-500">
                  v{appInfo?.version || "0.1.0"}
                </span>
              </div>
              <div className="flex items-center gap-1.5 mt-0.5">
                <span className="text-[11px] text-zinc-500 dark:text-zinc-400 truncate">
                  {projectDisplay}
                </span>
                {dirty && (
                  <span
                    className="h-1.5 w-1.5 rounded-full bg-blue-500 shrink-0"
                    title="Unsaved changes"
                  />
                )}
              </div>
            </div>
          </div>
        </div>

        {/* Navigation Links */}
        <nav className="p-2 space-y-0.5">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeSection === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveSection(item.id)}
                className={cn(
                  "w-full flex items-center justify-between px-2.5 py-2 rounded-md text-xs font-medium transition-colors cursor-pointer",
                  active
                    ? "bg-zinc-200/80 dark:bg-zinc-800/90 text-zinc-950 dark:text-zinc-50 shadow-2xs"
                    : "text-zinc-600 dark:text-zinc-400 hover:text-zinc-900 dark:hover:text-zinc-200 hover:bg-zinc-200/45 dark:hover:bg-zinc-800/45"
                )}
              >
                <span className="flex items-center gap-2.5 min-w-0">
                  <Icon
                    className={cn(
                      "w-4 h-4 shrink-0",
                      active
                        ? "text-blue-600 dark:text-blue-400"
                        : "text-zinc-400 dark:text-zinc-500"
                    )}
                  />
                  <span className="truncate">{item.label}</span>
                </span>
                {item.badge && (
                  <Badge variant={item.badgeVariant || "neutral"}>
                    {item.badge}
                  </Badge>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Footer Actions */}
      <div className="p-2.5 border-t border-zinc-200/80 dark:border-zinc-800/80 space-y-1.5">
        <Button
          variant="outline"
          className="w-full justify-start"
          onClick={() => openProjectDialog()}
        >
          <FolderOpen className="w-3.5 h-3.5 text-zinc-400" />
          <span>Open Project (.toml)</span>
        </Button>
        <Button
          variant="secondary"
          className="w-full justify-start"
          onClick={() => saveProjectAction(false)}
        >
          <Save className="w-3.5 h-3.5 text-blue-500" />
          <span>Save Project</span>
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="w-full justify-between text-zinc-500 dark:text-zinc-400"
          onClick={() => setAboutOpen(true)}
        >
          <span className="inline-flex items-center gap-2">
            <Info className="w-3.5 h-3.5" />
            <span>About</span>
          </span>
          <span className="font-mono text-[10px]">
            v{appInfo?.version || "0.1.0"}
          </span>
        </Button>
      </div>
    </aside>
  );
}
