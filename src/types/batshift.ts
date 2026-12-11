export type ScriptType = "batch" | "power_shell";
export type ExecutionMode = "console" | "gui";
export type Architecture = "x64" | "x86" | "arm64";
export type UacLevel = "as_invoker" | "require_administrator";
export type WorkingDirMode = "caller" | "temp_dir";
export type EncryptionMode = "none" | "obfuscated_key" | "password";
export type NavSection = "editor" | "application" | "files" | "identity" | "security";

export interface EmbeddedFileDto {
  source: string;
  target: string;
  size: number;
}

export interface ProjectDto {
  name: string;
  scriptPath: string | null;
  scriptContent: string;
  scriptType: ScriptType;
  executionMode: ExecutionMode;
  architecture: Architecture;
  uacLevel: UacLevel;
  workingDir: WorkingDirMode;
  utf8Mode: boolean;
  pwsh: boolean;
  compressionLevel: number;
  outputPath: string | null;
  embeddedFiles: EmbeddedFileDto[];
  iconPath: string | null;
  fileVersion: string;
  productVersion: string;
  productName: string;
  companyName: string;
  fileDescription: string;
  legalCopyright: string;
  originalFilename: string;
  encryptionMode: EncryptionMode;
  signingEnabled: boolean;
  pfxPath: string | null;
  timestampUrl: string;
  signtoolPath: string | null;
}

export interface LoadedProjectResponse {
  projectFilePath: string;
  project: ProjectDto;
}

export interface AppInfo {
  version: string;
  signtoolPath: string | null;
  stubsReady: boolean;
  availableArchitectures: Architecture[];
  micaApplied: boolean;
}

export interface IconPreviewResult {
  dataUrl16: string;
  dataUrl32: string;
  dataUrl64: string;
}

export interface FileMetaResult {
  path: string;
  name: string;
  size: number;
}

export interface BuildOutput {
  output_path: string;
  final_exe_size: number;
  raw_archive_size: number;
  packed_payload_size: number;
  embedded_file_count: number;
  signed: boolean;
  signing_note: string | null;
  elapsed_ms: number;
}

export interface BuildLogEntry {
  id: number;
  timestamp: string;
  level: "info" | "success" | "error";
  message: string;
}

export interface TestRunLine {
  id: number;
  stream: "stdout" | "stderr" | "system";
  line: string;
}
