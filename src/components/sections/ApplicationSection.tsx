import { useProjectStore } from "@/store/useProjectStore";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  Input,
  SegmentedControl,
  SettingRow,
  Switch,
} from "../ui/primitives";

export function ApplicationSection() {
  const { project, updateProject, setScriptType, appInfo } = useProjectStore();
  const availArchs = appInfo?.availableArchitectures ?? ["x64"];

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="max-w-3xl mx-auto space-y-5">
        <div>
          <h1 className="text-base font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
            Application & Runtime
          </h1>
          <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-1">
            Configure the script engine, Windows subsystem behavior, UAC
            elevation manifest, and Zstd compression.
          </p>
        </div>

        {/* Project & Script Host */}
        <Card>
          <CardHeader>
            <CardTitle>Script Engine</CardTitle>
            <CardDescription>
              Choose the interpreter host and script execution defaults.
            </CardDescription>
          </CardHeader>
          <CardContent className="pt-2">
            <SettingRow
              title="Project Name"
              description="Logical name for your project and default output binary filename."
            >
              <Input
                value={project.name}
                onChange={(e) => updateProject({ name: e.target.value })}
                className="w-56"
                placeholder="MyTool"
              />
            </SettingRow>

            <SettingRow
              title="Script Type"
              description="Batch runs via cmd.exe /d /s /c; PowerShell runs with -NoProfile -ExecutionPolicy Bypass."
            >
              <SegmentedControl
                value={project.scriptType}
                onChange={(val) => setScriptType(val)}
                options={[
                  { value: "batch", label: "Batch (.bat)" },
                  { value: "power_shell", label: "PowerShell (.ps1)" },
                ]}
              />
            </SettingRow>

            {project.scriptType === "power_shell" && (
              <SettingRow
                title="Prefer PowerShell 7 (pwsh.exe)"
                description="Use cross-platform pwsh.exe instead of built-in Windows PowerShell 5.1 (powershell.exe)."
              >
                <Switch
                  checked={project.pwsh}
                  onCheckedChange={(pwsh) => updateProject({ pwsh })}
                />
              </SettingRow>
            )}

            <SettingRow
              title="UTF-8 Codepage Mode"
              description="Prepend @chcp 65001 >nul for Batch scripts so Unicode output and filenames render accurately."
            >
              <Switch
                checked={project.utf8Mode}
                onCheckedChange={(utf8Mode) => updateProject({ utf8Mode })}
              />
            </SettingRow>
          </CardContent>
        </Card>

        {/* Executable Target & Subsystem */}
        <Card>
          <CardHeader>
            <CardTitle>Windows Binary & Elevation</CardTitle>
            <CardDescription>
              Controls console attachment, target CPU architecture, and PE
              manifest privileges.
            </CardDescription>
          </CardHeader>
          <CardContent className="pt-2">
            <SettingRow
              title="Execution Mode"
              description="Console inherits stdin/stdout/stderr for terminal use; Invisible/GUI uses CREATE_NO_WINDOW with zero flash."
            >
              <SegmentedControl
                value={project.executionMode}
                onChange={(executionMode) => updateProject({ executionMode })}
                options={[
                  { value: "console", label: "Console" },
                  { value: "gui", label: "Invisible / GUI" },
                ]}
              />
            </SettingRow>

            <SettingRow
              title="Target Architecture"
              description="Select the PE stub target architecture. Additional architectures require their Rust target stubs to be built."
            >
              <SegmentedControl
                value={project.architecture}
                onChange={(architecture) => updateProject({ architecture })}
                options={[
                  {
                    value: "x64",
                    label: "x64",
                    disabled: !availArchs.includes("x64"),
                    title: availArchs.includes("x64")
                      ? "64-bit Windows (x86_64)"
                      : "x64 stub not bundled",
                  },
                  {
                    value: "x86",
                    label: "x86",
                    disabled: !availArchs.includes("x86"),
                    title: availArchs.includes("x86")
                      ? "32-bit Windows (i686)"
                      : "x86 stub not bundled — build with i686-pc-windows-msvc",
                  },
                  {
                    value: "arm64",
                    label: "ARM64",
                    disabled: !availArchs.includes("arm64"),
                    title: availArchs.includes("arm64")
                      ? "Windows ARM64 (aarch64)"
                      : "ARM64 stub not bundled — build with aarch64-pc-windows-msvc",
                  },
                ]}
              />
            </SettingRow>

            <SettingRow
              title="UAC Elevation Level"
              description="Embedded in RT_MANIFEST (ID 1). Require Administrator prompts for UAC elevation on launch."
            >
              <SegmentedControl
                value={project.uacLevel}
                onChange={(uacLevel) => updateProject({ uacLevel })}
                options={[
                  { value: "as_invoker", label: "As Invoker" },
                  { value: "require_administrator", label: "Require Admin" },
                ]}
              />
            </SettingRow>

            <SettingRow
              title="Working Directory (%CD%)"
              description="Keep the caller's working directory or switch into the extracted %BATSHIFT_DIR% temp folder."
            >
              <SegmentedControl
                value={project.workingDir}
                onChange={(workingDir) => updateProject({ workingDir })}
                options={[
                  { value: "caller", label: "Caller (%CD%)" },
                  { value: "temp_dir", label: "Temp (%BATSHIFT_DIR%)" },
                ]}
              />
            </SettingRow>
          </CardContent>
        </Card>

        {/* Compression */}
        <Card>
          <CardHeader>
            <CardTitle>Payload Packaging</CardTitle>
            <CardDescription>
              Payloads are stored inside the PE RT_RCDATA resource table with
              Zstd compression.
            </CardDescription>
          </CardHeader>
          <CardContent className="pt-2">
            <SettingRow
              title={`Zstd Compression Level (${project.compressionLevel})`}
              description="Higher levels produce smaller executables with slightly longer build times. Runtime decompression stays fast."
            >
              <div className="flex items-center gap-3 w-52">
                <input
                  type="range"
                  min={1}
                  max={22}
                  value={project.compressionLevel}
                  onChange={(e) =>
                    updateProject({ compressionLevel: Number(e.target.value) })
                  }
                  className="w-full accent-blue-600 cursor-pointer"
                />
                <span className="text-xs font-mono w-6 text-right text-zinc-700 dark:text-zinc-300">
                  {project.compressionLevel}
                </span>
              </div>
            </SettingRow>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
