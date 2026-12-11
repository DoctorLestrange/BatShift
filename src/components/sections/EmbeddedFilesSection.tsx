import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { FileArchive, FolderPlus, Plus, Trash2, UploadCloud } from "lucide-react";
import { useProjectStore } from "@/store/useProjectStore";
import { addEmbeddedFilesFromPaths, browseEmbeddedFiles } from "@/lib/tauriApi";
import { cn, formatBytes } from "@/lib/utils";
import { Badge, Button, Card, Input } from "../ui/primitives";

export function EmbeddedFilesSection() {
  const { project, removeEmbeddedFile, updateEmbeddedTarget } =
    useProjectStore();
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
          if (event.payload.paths.length > 0) {
            addEmbeddedFilesFromPaths(event.payload.paths);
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
  }, []);

  const totalSize = project.embeddedFiles.reduce((acc, f) => acc + f.size, 0);

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="max-w-4xl mx-auto space-y-5">
        <div className="flex items-start justify-between gap-4">
          <div>
            <h1 className="text-base font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
              Embedded Files
            </h1>
            <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-1">
              Bundled files are compressed into{" "}
              <code className="px-1 py-0.5 rounded bg-zinc-200/70 dark:bg-zinc-800 text-[11px]">
                BATSHIFT_PAYLOAD
              </code>{" "}
              and extracted at runtime to{" "}
              <code className="px-1 py-0.5 rounded bg-zinc-200/70 dark:bg-zinc-800 text-[11px]">
                %BATSHIFT_DIR%
              </code>
              .
            </p>
          </div>
          <Button onClick={() => browseEmbeddedFiles()}>
            <Plus className="w-3.5 h-3.5" />
            <span>Add Files</span>
          </Button>
        </div>

        {/* Dropzone */}
        <div
          onClick={() => browseEmbeddedFiles()}
          className={cn(
            "rounded-lg border-2 border-dashed p-7 text-center transition-colors cursor-pointer",
            dragging
              ? "border-blue-500 bg-blue-500/10"
              : "border-zinc-300 dark:border-zinc-800 hover:border-zinc-400 dark:hover:border-zinc-700 bg-zinc-50/50 dark:bg-zinc-900/35"
          )}
        >
          <UploadCloud
            className={cn(
              "w-7 h-7 mx-auto mb-2",
              dragging
                ? "text-blue-500"
                : "text-zinc-400 dark:text-zinc-500"
            )}
          />
          <div className="text-xs font-medium text-zinc-800 dark:text-zinc-200">
            Drop files here or click to browse
          </div>
          <div className="text-[11px] text-zinc-500 dark:text-zinc-400 mt-1">
            Add tools, DLLs, JSON configs, or archives. Target paths are
            relative to %BATSHIFT_DIR%.
          </div>
        </div>

        {/* File Table */}
        <Card className="overflow-hidden">
          <div className="px-4 py-2.5 border-b border-zinc-200 dark:border-zinc-800/80 flex items-center justify-between text-xs">
            <div className="flex items-center gap-2 font-medium text-zinc-800 dark:text-zinc-200">
              <FileArchive className="w-3.5 h-3.5 text-blue-500" />
              <span>Bundled Assets ({project.embeddedFiles.length})</span>
            </div>
            <Badge>{formatBytes(totalSize)} uncompressed</Badge>
          </div>

          {project.embeddedFiles.length === 0 ? (
            <div className="p-10 text-center">
              <FolderPlus className="w-6 h-6 mx-auto text-zinc-400 dark:text-zinc-600 mb-2" />
              <div className="text-xs text-zinc-500 dark:text-zinc-400">
                No embedded files yet. Your executable will package only the
                script.
              </div>
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="border-b border-zinc-200 dark:border-zinc-800/80 text-[11px] text-zinc-500 dark:text-zinc-400 bg-zinc-50/70 dark:bg-zinc-950/40">
                    <th className="py-2 px-4 font-medium">Filename</th>
                    <th className="py-2 px-4 font-medium">Source Path</th>
                    <th className="py-2 px-4 font-medium">
                      Target in %BATSHIFT_DIR%
                    </th>
                    <th className="py-2 px-4 font-medium text-right">Size</th>
                    <th className="py-2 px-3 w-10"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100 dark:divide-zinc-800/60 text-xs">
                  {project.embeddedFiles.map((file, idx) => {
                    const name =
                      file.source.split(/[/\\]/).pop() || file.target;
                    return (
                      <tr
                        key={`${file.source}-${idx}`}
                        className="hover:bg-zinc-50/80 dark:hover:bg-zinc-800/30"
                      >
                        <td className="py-2.5 px-4 font-medium text-zinc-900 dark:text-zinc-100 whitespace-nowrap">
                          {name}
                        </td>
                        <td
                          className="py-2.5 px-4 text-[11px] font-mono text-zinc-500 dark:text-zinc-400 max-w-[230px] truncate"
                          title={file.source}
                        >
                          {file.source}
                        </td>
                        <td className="py-2 px-4 min-w-[200px]">
                          <Input
                            value={file.target}
                            onChange={(e) =>
                              updateEmbeddedTarget(idx, e.target.value)
                            }
                            className="h-7 text-[11px] font-mono"
                            placeholder="assets/file.bin"
                          />
                        </td>
                        <td className="py-2.5 px-4 text-right font-mono text-[11px] text-zinc-500 dark:text-zinc-400 whitespace-nowrap">
                          {formatBytes(file.size)}
                        </td>
                        <td className="py-2 px-3 text-right">
                          <button
                            type="button"
                            onClick={() => removeEmbeddedFile(idx)}
                            title="Remove file"
                            className="p-1 rounded text-zinc-400 hover:text-red-500 hover:bg-red-500/10 transition-colors cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}
