import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useProjectStore } from "@/store/useProjectStore";
import type {
  AppInfo,
  BuildOutput,
  FileMetaResult,
  IconPreviewResult,
  LoadedProjectResponse,
  ScriptType,
} from "@/types/batshift";

export async function fetchAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("get_app_info");
}

export async function refreshIconPreview(iconPath: string | null) {
  const store = useProjectStore.getState();
  if (!iconPath) {
    store.setIconPreview(null);
    return;
  }
  try {
    const preview = await invoke<IconPreviewResult>("inspect_icon_preview", {
      path: iconPath,
    });
    store.setIconPreview(preview);
  } catch (err) {
    store.setIconPreview(null);
    store.showToast({
      kind: "error",
      title: "Icon Preview Failed",
      description: String(err),
    });
  }
}

export async function openProjectDialog() {
  const selected = await open({
    title: "Open BatShift Project",
    filters: [{ name: "BatShift Project", extensions: ["toml"] }],
    multiple: false,
  });
  if (!selected || typeof selected !== "string") return;

  const store = useProjectStore.getState();
  try {
    const res = await invoke<LoadedProjectResponse>("load_project", {
      path: selected,
    });
    store.setLoadedProject(res.projectFilePath, res.project);
    await refreshIconPreview(res.project.iconPath);
    store.showToast({
      kind: "info",
      title: "Project Loaded",
      description: res.projectFilePath,
    });
  } catch (err) {
    store.showToast({
      kind: "error",
      title: "Failed to Open Project",
      description: String(err),
    });
  }
}

export async function saveProjectAction(forceSaveAs = false): Promise<boolean> {
  const store = useProjectStore.getState();
  let targetPath = forceSaveAs ? null : store.projectFilePath;

  if (!targetPath) {
    const safeName = (store.project.name || "project")
      .replace(/[^a-zA-Z0-9._-]+/g, "_")
      .toLowerCase();
    const chosen = await save({
      title: "Save BatShift Project",
      defaultPath: `${safeName}.batshift.toml`,
      filters: [{ name: "BatShift Project", extensions: ["toml"] }],
    });
    if (!chosen) return false;
    targetPath = chosen;
  }

  try {
    const savedPath = await invoke<string>("save_project", {
      path: targetPath,
      project: store.project,
    });
    store.markSaved(savedPath);
    store.showToast({
      kind: "success",
      title: "Project Saved",
      description: savedPath,
    });
    return true;
  } catch (err) {
    store.showToast({
      kind: "error",
      title: "Save Failed",
      description: String(err),
    });
    return false;
  }
}

export async function importScriptAction() {
  const selected = await open({
    title: "Import Batch or PowerShell Script",
    filters: [
      { name: "Scripts", extensions: ["bat", "cmd", "ps1"] },
      { name: "All Files", extensions: ["*"] },
    ],
    multiple: false,
  });
  if (!selected || typeof selected !== "string") return;

  const store = useProjectStore.getState();
  try {
    const [content, scriptType] = await invoke<[string, ScriptType]>(
      "read_script_file",
      { path: selected }
    );
    const baseName = selected.split(/[/\\]/).pop()?.replace(/\.[^.]+$/, "") || "Project";
    store.updateProject({
      scriptPath: null,
      scriptContent: content,
      scriptType,
      name: store.project.name === "New Project" ? baseName : store.project.name,
    });
    store.showToast({
      kind: "info",
      title: "Script Imported",
      description: `Loaded content from ${selected}`,
    });
  } catch (err) {
    store.showToast({
      kind: "error",
      title: "Failed to Import Script",
      description: String(err),
    });
  }
}

export async function addEmbeddedFilesFromPaths(paths: string[]) {
  const store = useProjectStore.getState();
  const collected = [];
  for (const path of paths) {
    try {
      const meta = await invoke<FileMetaResult>("get_file_metadata", { path });
      collected.push({
        source: meta.path,
        target: meta.name,
        size: meta.size,
      });
    } catch (err) {
      store.showToast({
        kind: "error",
        title: "Could Not Add File",
        description: String(err),
      });
    }
  }
  if (collected.length > 0) {
    store.addEmbeddedFiles(collected);
  }
}

export async function browseEmbeddedFiles() {
  const selected = await open({
    title: "Select Files to Embed",
    multiple: true,
  });
  if (!selected) return;
  const list = Array.isArray(selected) ? selected : [selected];
  await addEmbeddedFilesFromPaths(list);
}

export async function browseIconFile() {
  const selected = await open({
    title: "Select Application Icon",
    filters: [
      { name: "Images & Icons", extensions: ["png", "svg", "ico", "jpg", "jpeg", "webp"] },
    ],
    multiple: false,
  });
  if (!selected || typeof selected !== "string") return;
  useProjectStore.getState().updateProject({ iconPath: selected });
  await refreshIconPreview(selected);
}

export async function browseOutputExePath(): Promise<string | null> {
  const store = useProjectStore.getState();
  const safeName = (store.project.name || "app").replace(/[^a-zA-Z0-9._-]+/g, "_");
  const chosen = await save({
    title: "Select Output Executable Path",
    defaultPath: store.project.outputPath || `${safeName}.exe`,
    filters: [{ name: "Windows Executable", extensions: ["exe"] }],
  });
  if (chosen) {
    store.updateProject({ outputPath: chosen });
  }
  return chosen;
}

export async function buildExeAction() {
  const store = useProjectStore.getState();
  if (store.building) return;

  if (!store.project.scriptContent.trim()) {
    store.setActiveSection("editor");
    store.showToast({
      kind: "error",
      title: "Script Is Empty",
      description: "Enter Batch or PowerShell script code before building.",
    });
    return;
  }

  if (store.project.encryptionMode === "password" && !store.payloadPassword) {
    store.setActiveSection("security");
    store.showToast({
      kind: "error",
      title: "Encryption Password Required",
      description: "Enter a payload password in Security & Signing before building.",
    });
    return;
  }

  if (store.project.signingEnabled && !store.project.pfxPath?.trim()) {
    store.setActiveSection("security");
    store.showToast({
      kind: "error",
      title: "Signing Certificate Required",
      description: "Select a .pfx certificate or disable Authenticode signing.",
    });
    return;
  }

  let outPath = store.project.outputPath?.trim() || "";
  if (!outPath) {
    const picked = await browseOutputExePath();
    if (!picked) return;
    outPath = picked;
  }

  store.setBuilding(true);
  store.setBuildLogOpen(true);

  try {
    const result = await invoke<BuildOutput>("build_exe", {
      payload: {
        project: store.project,
        projectFilePath: store.projectFilePath,
        outputPath: outPath,
        payloadPassword: store.payloadPassword || null,
        pfxPassword: store.pfxPassword || null,
      },
    });
    store.setLastBuildOutput(result);
    store.showToast({
      kind: "success",
      title: "Executable Built",
      description: `${result.output_path} (${result.elapsed_ms} ms)`,
      explorerPath: result.output_path,
    });
  } catch (err) {
    store.showToast({
      kind: "error",
      title: "Build Failed",
      description: String(err),
    });
  } finally {
    store.setBuilding(false);
  }
}

export async function startTestRunAction() {
  const store = useProjectStore.getState();
  store.setActiveSection("editor");
  store.setTestRunOpen(true);
  store.clearTestLines();
  store.setTestRunning(true);
  store.appendTestLine("system", `> Starting ${store.project.scriptType === "power_shell" ? "PowerShell" : "Batch"} test run...`);

  try {
    await invoke("start_test_run", {
      payload: {
        scriptContent: store.project.scriptContent,
        scriptType: store.project.scriptType,
        workingDir: store.project.workingDir,
        utf8Mode: store.project.utf8Mode,
        pwsh: store.project.pwsh,
        embeddedFiles: store.project.embeddedFiles,
        baseDir: store.projectFilePath,
        args: store.testArgs,
      },
    });
  } catch (err) {
    store.appendTestLine("stderr", `Failed to start test run: ${String(err)}`);
    store.setTestRunning(false);
  }
}

export async function stopTestRunAction() {
  await invoke("stop_test_run");
  const store = useProjectStore.getState();
  store.appendTestLine("system", "> Process terminated by user.");
  store.setTestRunning(false);
}

export async function openInExplorerAction(path: string) {
  await invoke("open_in_explorer", { path });
}

export async function openExternalUrl(url: string) {
  await invoke("open_external_url", { url });
}
