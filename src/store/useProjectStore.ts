import { create } from "zustand";
import type {
  AppInfo,
  BuildLogEntry,
  BuildOutput,
  EmbeddedFileDto,
  IconPreviewResult,
  NavSection,
  ProjectDto,
  ScriptType,
  TestRunLine,
} from "@/types/batshift";

const DEFAULT_BATCH_SCRIPT = `@echo off
setlocal enabledelayedexpansion
echo BatShift Executable: %BATSHIFT_EXE%
echo Embedded Assets Dir: %BATSHIFT_DIR%
echo Working Directory:   %CD%
echo Arguments Passed:    %*
exit /b 0
`;

const DEFAULT_PS_SCRIPT = `$ErrorActionPreference = "Stop"
Write-Output "BatShift Executable: $env:BATSHIFT_EXE"
Write-Output "Embedded Assets Dir: $env:BATSHIFT_DIR"
Write-Output "Working Directory:   $PWD"
Write-Output ("Arguments Passed:    " + ($args -join " "))
exit 0
`;

export function createDefaultProject(): ProjectDto {
  return {
    name: "New Project",
    scriptPath: null,
    scriptContent: DEFAULT_BATCH_SCRIPT,
    scriptType: "batch",
    executionMode: "console",
    architecture: "x64",
    uacLevel: "as_invoker",
    workingDir: "caller",
    utf8Mode: true,
    pwsh: false,
    compressionLevel: 11,
    outputPath: null,
    embeddedFiles: [],
    iconPath: null,
    fileVersion: "1.0.0.0",
    productVersion: "1.0.0.0",
    productName: "New Project",
    companyName: "",
    fileDescription: "",
    legalCopyright: "",
    originalFilename: "",
    encryptionMode: "none",
    signingEnabled: false,
    pfxPath: null,
    timestampUrl: "http://timestamp.digicert.com",
    signtoolPath: null,
  };
}

export interface ToastNotice {
  id: number;
  kind: "success" | "error" | "info";
  title: string;
  description?: string;
  explorerPath?: string;
}

interface ProjectStore {
  activeSection: NavSection;
  theme: "dark" | "light";
  project: ProjectDto;
  projectFilePath: string | null;
  dirty: boolean;
  wordWrap: boolean;

  // Ephemeral secrets — never written to batshift.toml
  payloadPassword: string;
  pfxPassword: string;

  iconPreview: IconPreviewResult | null;
  appInfo: AppInfo | null;
  aboutOpen: boolean;

  // Test Runner
  testRunOpen: boolean;
  testRunning: boolean;
  testArgs: string;
  testLines: TestRunLine[];
  testExitCode: number | null;

  // Build state
  buildLogOpen: boolean;
  building: boolean;
  buildLogs: BuildLogEntry[];
  lastBuildOutput: BuildOutput | null;
  toast: ToastNotice | null;

  setActiveSection: (section: NavSection) => void;
  toggleTheme: () => void;
  setWordWrap: (wrap: boolean) => void;
  setAppInfo: (info: AppInfo) => void;
  setIconPreview: (preview: IconPreviewResult | null) => void;
  setAboutOpen: (open: boolean) => void;

  updateProject: (patch: Partial<ProjectDto>) => void;
  setScriptType: (type: ScriptType) => void;
  addEmbeddedFiles: (items: EmbeddedFileDto[]) => void;
  removeEmbeddedFile: (index: number) => void;
  updateEmbeddedTarget: (index: number, target: string) => void;

  setLoadedProject: (filePath: string, project: ProjectDto) => void;
  markSaved: (filePath: string) => void;
  newProject: () => void;

  setPayloadPassword: (pw: string) => void;
  setPfxPassword: (pw: string) => void;

  setTestRunOpen: (open: boolean) => void;
  setTestRunning: (running: boolean) => void;
  setTestArgs: (args: string) => void;
  appendTestLine: (stream: TestRunLine["stream"], line: string) => void;
  clearTestLines: () => void;
  setTestExitCode: (code: number | null) => void;

  setBuildLogOpen: (open: boolean) => void;
  setBuilding: (building: boolean) => void;
  appendBuildLog: (level: BuildLogEntry["level"], message: string) => void;
  clearBuildLogs: () => void;
  setLastBuildOutput: (out: BuildOutput | null) => void;
  showToast: (notice: Omit<ToastNotice, "id">) => void;
  dismissToast: () => void;
}

let seqId = 1;

function getInitialTheme(): "dark" | "light" {
  try {
    const saved = localStorage.getItem("batshift-theme");
    if (saved === "light" || saved === "dark") return saved;
  } catch {
    // ignore
  }
  return "dark";
}

export const useProjectStore = create<ProjectStore>((set) => ({
  activeSection: "editor",
  theme: getInitialTheme(),
  project: createDefaultProject(),
  projectFilePath: null,
  dirty: false,
  wordWrap: false,

  payloadPassword: "",
  pfxPassword: "",
  iconPreview: null,
  appInfo: null,
  aboutOpen: false,

  testRunOpen: false,
  testRunning: false,
  testArgs: "",
  testLines: [],
  testExitCode: null,

  buildLogOpen: false,
  building: false,
  buildLogs: [],
  lastBuildOutput: null,
  toast: null,

  setActiveSection: (activeSection) => set({ activeSection }),
  toggleTheme: () =>
    set((state) => {
      const next = state.theme === "dark" ? "light" : "dark";
      try {
        localStorage.setItem("batshift-theme", next);
      } catch {
        // ignore
      }
      return { theme: next };
    }),
  setWordWrap: (wordWrap) => set({ wordWrap }),
  setAppInfo: (appInfo) => set({ appInfo }),
  setIconPreview: (iconPreview) => set({ iconPreview }),
  setAboutOpen: (aboutOpen) => set({ aboutOpen }),

  updateProject: (patch) =>
    set((state) => ({
      project: { ...state.project, ...patch },
      dirty: true,
    })),

  setScriptType: (scriptType) =>
    set((state) => {
      const wasDefaultBatch = state.project.scriptContent.trim() === DEFAULT_BATCH_SCRIPT.trim();
      const wasDefaultPs = state.project.scriptContent.trim() === DEFAULT_PS_SCRIPT.trim();
      let nextContent = state.project.scriptContent;
      if (scriptType === "power_shell" && wasDefaultBatch) {
        nextContent = DEFAULT_PS_SCRIPT;
      } else if (scriptType === "batch" && wasDefaultPs) {
        nextContent = DEFAULT_BATCH_SCRIPT;
      }
      return {
        project: {
          ...state.project,
          scriptType,
          scriptContent: nextContent,
        },
        dirty: true,
      };
    }),

  addEmbeddedFiles: (items) =>
    set((state) => {
      const existing = new Set(state.project.embeddedFiles.map((f) => f.source.toLowerCase()));
      const next = [...state.project.embeddedFiles];
      for (const item of items) {
        if (!existing.has(item.source.toLowerCase())) {
          next.push(item);
          existing.add(item.source.toLowerCase());
        }
      }
      return {
        project: { ...state.project, embeddedFiles: next },
        dirty: true,
      };
    }),

  removeEmbeddedFile: (index) =>
    set((state) => ({
      project: {
        ...state.project,
        embeddedFiles: state.project.embeddedFiles.filter((_, i) => i !== index),
      },
      dirty: true,
    })),

  updateEmbeddedTarget: (index, target) =>
    set((state) => ({
      project: {
        ...state.project,
        embeddedFiles: state.project.embeddedFiles.map((f, i) =>
          i === index ? { ...f, target } : f
        ),
      },
      dirty: true,
    })),

  setLoadedProject: (projectFilePath, project) =>
    set({
      projectFilePath,
      project,
      dirty: false,
      payloadPassword: "",
      pfxPassword: "",
      iconPreview: null,
    }),

  markSaved: (projectFilePath) =>
    set({
      projectFilePath,
      dirty: false,
    }),

  newProject: () =>
    set({
      project: createDefaultProject(),
      projectFilePath: null,
      dirty: false,
      payloadPassword: "",
      pfxPassword: "",
      iconPreview: null,
      lastBuildOutput: null,
    }),

  setPayloadPassword: (payloadPassword) => set({ payloadPassword }),
  setPfxPassword: (pfxPassword) => set({ pfxPassword }),

  setTestRunOpen: (testRunOpen) => set({ testRunOpen }),
  setTestRunning: (testRunning) => set({ testRunning }),
  setTestArgs: (testArgs) => set({ testArgs }),
  appendTestLine: (stream, line) =>
    set((state) => ({
      testLines: [...state.testLines.slice(-1500), { id: seqId++, stream, line }],
    })),
  clearTestLines: () => set({ testLines: [], testExitCode: null }),
  setTestExitCode: (testExitCode) => set({ testExitCode }),

  setBuildLogOpen: (buildLogOpen) => set({ buildLogOpen }),
  setBuilding: (building) => set({ building }),
  appendBuildLog: (level, message) =>
    set((state) => {
      const now = new Date();
      const timestamp = now.toLocaleTimeString([], {
        hour12: false,
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
      return {
        buildLogs: [...state.buildLogs.slice(-400), { id: seqId++, timestamp, level, message }],
      };
    }),
  clearBuildLogs: () => set({ buildLogs: [] }),
  setLastBuildOutput: (lastBuildOutput) => set({ lastBuildOutput }),
  showToast: (notice) => set({ toast: { ...notice, id: seqId++ } }),
  dismissToast: () => set({ toast: null }),
}));
