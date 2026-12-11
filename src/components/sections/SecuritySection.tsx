import { open } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, FileKey2, Lock, ShieldAlert, ShieldCheck } from "lucide-react";
import { useProjectStore } from "@/store/useProjectStore";
import {
  Badge,
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  Input,
  Label,
  SegmentedControl,
  SettingRow,
  Switch,
} from "../ui/primitives";

export function SecuritySection() {
  const {
    project,
    updateProject,
    payloadPassword,
    setPayloadPassword,
    pfxPassword,
    setPfxPassword,
    appInfo,
  } = useProjectStore();

  const browsePfx = async () => {
    const selected = await open({
      title: "Select Authenticode Certificate (.pfx)",
      filters: [{ name: "PKCS#12 Certificate", extensions: ["pfx", "p12"] }],
      multiple: false,
    });
    if (selected && typeof selected === "string") {
      updateProject({ pfxPath: selected });
    }
  };

  const browseSigntool = async () => {
    const selected = await open({
      title: "Locate signtool.exe",
      filters: [{ name: "Executable", extensions: ["exe"] }],
      multiple: false,
    });
    if (selected && typeof selected === "string") {
      updateProject({ signtoolPath: selected });
    }
  };

  const detectedSigntool = project.signtoolPath || appInfo?.signtoolPath;

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="max-w-3xl mx-auto space-y-5">
        <div>
          <h1 className="text-base font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
            Security & Code Signing
          </h1>
          <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-1">
            Protect embedded payloads with AES-256-GCM encryption and sign the
            output PE binary with Authenticode.
          </p>
        </div>

        {/* Payload Encryption */}
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <div>
                <CardTitle className="flex items-center gap-2">
                  <Lock className="w-4 h-4 text-blue-500" />
                  <span>Payload Encryption (AES-256-GCM)</span>
                </CardTitle>
                <CardDescription>
                  Encrypts the Zstd-compressed script & embedded assets inside{" "}
                  <code className="text-[11px]">BATSHIFT_PAYLOAD</code>.
                </CardDescription>
              </div>
              {project.encryptionMode !== "none" && (
                <Badge variant="accent">AES-256-GCM</Badge>
              )}
            </div>
          </CardHeader>
          <CardContent className="pt-2 space-y-4">
            <SettingRow
              title="Encryption Mode"
              description="Obfuscated Key blocks casual string inspection; Password mode derives a PBKDF2 key and prompts at runtime."
            >
              <SegmentedControl
                value={project.encryptionMode}
                onChange={(encryptionMode) =>
                  updateProject({ encryptionMode })
                }
                options={[
                  { value: "none", label: "None" },
                  { value: "obfuscated_key", label: "Obfuscated Key" },
                  { value: "password", label: "Password Prompt" },
                ]}
              />
            </SettingRow>

            {project.encryptionMode === "password" && (
              <div className="p-3.5 rounded-lg border border-zinc-200 dark:border-zinc-800 bg-zinc-50/70 dark:bg-zinc-950/50 space-y-2">
                <Label>Runtime Unlock Password (Session Only)</Label>
                <Input
                  type="password"
                  value={payloadPassword}
                  onChange={(e) => setPayloadPassword(e.target.value)}
                  placeholder="Enter password required when launching the .exe"
                />
                <p className="text-[11px] text-zinc-500 dark:text-zinc-400">
                  Derived via PBKDF2-HMAC-SHA256 (100,000 rounds). Passwords are
                  never saved in plain text to <code>batshift.toml</code>.
                </p>
              </div>
            )}
          </CardContent>
        </Card>

        {/* Authenticode Signing */}
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <div>
                <CardTitle className="flex items-center gap-2">
                  <ShieldCheck className="w-4 h-4 text-emerald-500" />
                  <span>Authenticode Code Signing</span>
                </CardTitle>
                <CardDescription>
                  Signs the generated PE binary post-resource-injection via{" "}
                  <code className="text-[11px]">signtool.exe</code> with SHA-256
                  and RFC 3161 timestamping.
                </CardDescription>
              </div>
              {detectedSigntool ? (
                <Badge variant="success" className="gap-1">
                  <CheckCircle2 className="w-3 h-3" />
                  signtool ready
                </Badge>
              ) : (
                <Badge variant="warning" className="gap-1">
                  <ShieldAlert className="w-3 h-3" />
                  signtool not found
                </Badge>
              )}
            </div>
          </CardHeader>
          <CardContent className="pt-2 space-y-4">
            <SettingRow
              title="Enable Authenticode Signing"
              description="Automatically invoke signtool.exe after building the executable."
            >
              <Switch
                checked={project.signingEnabled}
                onCheckedChange={(signingEnabled) =>
                  updateProject({ signingEnabled })
                }
              />
            </SettingRow>

            <div className="space-y-3.5 pt-1">
              <div className="space-y-1.5">
                <Label>Certificate File (.pfx / .p12)</Label>
                <div className="flex gap-2">
                  <Input
                    value={project.pfxPath || ""}
                    onChange={(e) =>
                      updateProject({ pfxPath: e.target.value || null })
                    }
                    placeholder="C:\certs\codesign.pfx"
                    className="font-mono text-[11px]"
                  />
                  <Button variant="secondary" onClick={browsePfx}>
                    <FileKey2 className="w-3.5 h-3.5" />
                    <span>Browse</span>
                  </Button>
                </div>
              </div>

              <div className="space-y-1.5">
                <Label>Certificate Password (Session Only)</Label>
                <Input
                  type="password"
                  value={pfxPassword}
                  onChange={(e) => setPfxPassword(e.target.value)}
                  placeholder="Optional .pfx password (never written to batshift.toml)"
                />
              </div>

              <div className="space-y-1.5">
                <Label>RFC 3161 Timestamp Server URL</Label>
                <Input
                  value={project.timestampUrl}
                  onChange={(e) =>
                    updateProject({ timestampUrl: e.target.value })
                  }
                  placeholder="http://timestamp.digicert.com"
                  className="font-mono text-[11px]"
                />
              </div>

              <div className="space-y-1.5">
                <Label>signtool.exe Path (Optional Override)</Label>
                <div className="flex gap-2">
                  <Input
                    value={project.signtoolPath || ""}
                    onChange={(e) =>
                      updateProject({ signtoolPath: e.target.value || null })
                    }
                    placeholder={
                      appInfo?.signtoolPath ||
                      "Auto-detect from Windows Kits 10/11"
                    }
                    className="font-mono text-[11px]"
                  />
                  <Button variant="outline" onClick={browseSigntool}>
                    Locate
                  </Button>
                </div>
              </div>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
