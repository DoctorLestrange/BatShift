import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ImagePlus, Trash2, Upload } from "lucide-react";
import { useProjectStore } from "@/store/useProjectStore";
import { browseIconFile, refreshIconPreview } from "@/lib/tauriApi";
import { cn } from "@/lib/utils";
import {
  Button,
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
  Input,
  Label,
} from "../ui/primitives";

const ICON_EXTENSIONS = ["png", "svg", "ico", "jpg", "jpeg", "webp"];

export function IdentitySection() {
  const { project, updateProject, iconPreview } = useProjectStore();
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setDragging(true);
        } else if (event.payload.type === "leave") {
          setDragging(false);
        } else if (event.payload.type === "drop") {
          setDragging(false);
          const candidate = event.payload.paths.find((p) => {
            const ext = p.split(".").pop()?.toLowerCase() || "";
            return ICON_EXTENSIONS.includes(ext);
          });
          if (candidate) {
            updateProject({ iconPath: candidate });
            refreshIconPreview(candidate);
          }
        }
      })
      .then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [updateProject]);

  const clearIcon = () => {
    updateProject({ iconPath: null });
    refreshIconPreview(null);
  };

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="max-w-3xl mx-auto space-y-5">
        <div>
          <h1 className="text-base font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
            Identity & Icon
          </h1>
          <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-1">
            Configure the executable icon (multi-resolution{" "}
            <code className="text-[11px]">RT_GROUP_ICON</code>) and Windows
            Explorer <code className="text-[11px]">VS_VERSIONINFO</code>{" "}
            metadata.
          </p>
        </div>

        {/* Icon Card */}
        <Card>
          <CardHeader>
            <CardTitle>Application Icon</CardTitle>
            <CardDescription>
              Accepts PNG, SVG, JPG, WEBP, or ICO. BatShift automatically
              generates 16, 32, 48, 64, 128, and 256px frames.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className="flex flex-col sm:flex-row gap-5 items-start">
              {/* Dropzone */}
              <div
                onClick={() => browseIconFile()}
                className={cn(
                  "w-full sm:w-52 h-40 rounded-lg border-2 border-dashed flex flex-col items-center justify-center p-4 text-center cursor-pointer transition-colors shrink-0",
                  dragging
                    ? "border-blue-500 bg-blue-500/10"
                    : "border-zinc-300 dark:border-zinc-700/80 hover:border-zinc-400 dark:hover:border-zinc-600 bg-zinc-50/70 dark:bg-zinc-950/50"
                )}
              >
                {iconPreview ? (
                  <img
                    src={iconPreview.dataUrl64}
                    alt="64px Icon Preview"
                    className="w-16 h-16 object-contain mb-2 drop-shadow-sm"
                  />
                ) : (
                  <ImagePlus className="w-8 h-8 text-zinc-400 dark:text-zinc-500 mb-2" />
                )}
                <div className="text-xs font-medium text-zinc-700 dark:text-zinc-200">
                  {iconPreview ? "Replace Icon" : "Drop or Choose Icon"}
                </div>
                <div className="text-[10px] text-zinc-500 dark:text-zinc-400 mt-0.5">
                  PNG / SVG / ICO / JPG
                </div>
              </div>

              {/* Multi-size Preview + File Path */}
              <div className="flex-1 min-w-0 space-y-3.5 w-full">
                <div>
                  <div className="text-xs font-medium text-zinc-700 dark:text-zinc-200 mb-2">
                    Multi-Resolution Preview
                  </div>
                  <div className="flex items-end gap-4 p-3 rounded-lg border border-zinc-200 dark:border-zinc-800 bg-zinc-50/70 dark:bg-zinc-950/50">
                    {[
                      { label: "64px", src: iconPreview?.dataUrl64, box: "w-16 h-16" },
                      { label: "32px", src: iconPreview?.dataUrl32, box: "w-8 h-8" },
                      { label: "16px", src: iconPreview?.dataUrl16, box: "w-4 h-4" },
                    ].map((item) => (
                      <div
                        key={item.label}
                        className="flex flex-col items-center gap-1.5"
                      >
                        <div className="w-16 h-16 rounded-md border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900 flex items-center justify-center">
                          {item.src ? (
                            <img
                              src={item.src}
                              alt={item.label}
                              className={cn(item.box, "object-contain")}
                            />
                          ) : (
                            <div
                              className={cn(
                                item.box,
                                "rounded bg-zinc-200/70 dark:bg-zinc-800/80"
                              )}
                            />
                          )}
                        </div>
                        <span className="text-[10px] font-mono text-zinc-500 dark:text-zinc-400">
                          {item.label}
                        </span>
                      </div>
                    ))}
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <Input
                    readOnly
                    value={project.iconPath || ""}
                    placeholder="Default Windows executable icon"
                    className="font-mono text-[11px]"
                  />
                  <Button variant="secondary" onClick={() => browseIconFile()}>
                    <Upload className="w-3.5 h-3.5" />
                    <span>Browse</span>
                  </Button>
                  {project.iconPath && (
                    <Button
                      variant="ghost"
                      size="icon"
                      onClick={clearIcon}
                      title="Remove Icon"
                    >
                      <Trash2 className="w-3.5 h-3.5 text-red-500" />
                    </Button>
                  )}
                </div>
              </div>
            </div>
          </CardContent>
        </Card>

        {/* Version & PE Metadata Card */}
        <Card>
          <CardHeader>
            <CardTitle>Version Information (RT_VERSION)</CardTitle>
            <CardDescription>
              Displayed in Windows File Properties → Details tab.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <div className="space-y-1.5">
                <Label>File Version</Label>
                <Input
                  value={project.fileVersion}
                  onChange={(e) =>
                    updateProject({ fileVersion: e.target.value })
                  }
                  placeholder="1.0.0.0"
                  className="font-mono"
                />
                <p className="text-[10px] text-zinc-500 dark:text-zinc-400">
                  4-part version quad (e.g. 1.2.0.0).
                </p>
              </div>

              <div className="space-y-1.5">
                <Label>Product Version</Label>
                <Input
                  value={project.productVersion}
                  onChange={(e) =>
                    updateProject({ productVersion: e.target.value })
                  }
                  placeholder="1.0.0.0"
                  className="font-mono"
                />
                <p className="text-[10px] text-zinc-500 dark:text-zinc-400">
                  Displayed alongside Product Name.
                </p>
              </div>

              <div className="space-y-1.5">
                <Label>Product Name</Label>
                <Input
                  value={project.productName}
                  onChange={(e) =>
                    updateProject({ productName: e.target.value })
                  }
                  placeholder="BatShift Utility"
                />
              </div>

              <div className="space-y-1.5">
                <Label>Company Name</Label>
                <Input
                  value={project.companyName}
                  onChange={(e) =>
                    updateProject({ companyName: e.target.value })
                  }
                  placeholder="Acme Corp"
                />
              </div>

              <div className="space-y-1.5 sm:col-span-2">
                <Label>File Description</Label>
                <Input
                  value={project.fileDescription}
                  onChange={(e) =>
                    updateProject({ fileDescription: e.target.value })
                  }
                  placeholder="Automated environment bootstrapper"
                />
              </div>

              <div className="space-y-1.5">
                <Label>Legal Copyright</Label>
                <Input
                  value={project.legalCopyright}
                  onChange={(e) =>
                    updateProject({ legalCopyright: e.target.value })
                  }
                  placeholder="Copyright © 2026 Acme Corp"
                />
              </div>

              <div className="space-y-1.5">
                <Label>Original Filename</Label>
                <Input
                  value={project.originalFilename}
                  onChange={(e) =>
                    updateProject({ originalFilename: e.target.value })
                  }
                  placeholder="mytool.exe (defaults to output filename)"
                />
              </div>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
