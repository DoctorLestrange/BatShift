import { useEffect, useRef } from "react";
import Editor, { type OnMount } from "@monaco-editor/react";
import type * as Monaco from "monaco-editor";
import {
  ChevronDown,
  ChevronUp,
  FileUp,
  Play,
  Search,
  Square,
  Terminal,
  Trash2,
  WrapText,
} from "lucide-react";
import { useProjectStore } from "@/store/useProjectStore";
import {
  importScriptAction,
  startTestRunAction,
  stopTestRunAction,
} from "@/lib/tauriApi";
import { cn } from "@/lib/utils";
import { Badge, Button, Input, SegmentedControl } from "../ui/primitives";

export function EditorSection() {
  const {
    project,
    theme,
    wordWrap,
    setWordWrap,
    updateProject,
    setScriptType,
    testRunOpen,
    setTestRunOpen,
    testRunning,
    testArgs,
    setTestArgs,
    testLines,
    clearTestLines,
    testExitCode,
  } = useProjectStore();

  const editorRef = useRef<Monaco.editor.IStandaloneCodeEditor | null>(null);
  const testEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (testRunOpen) {
      testEndRef.current?.scrollIntoView({ behavior: "smooth" });
    }
  }, [testLines, testRunOpen]);

  const handleEditorMount: OnMount = (editor) => {
    editorRef.current = editor;
  };

  const triggerFind = () => {
    editorRef.current?.getAction("actions.find")?.run();
  };

  return (
    <div className="h-full flex flex-col min-h-0">
      {/* Editor Toolbar */}
      <div className="h-11 px-4 border-b border-zinc-200 dark:border-zinc-800/80 bg-white/60 dark:bg-zinc-900/40 flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3">
          <SegmentedControl
            value={project.scriptType}
            onChange={(val) => setScriptType(val)}
            options={[
              { value: "batch", label: "Batch (.bat / .cmd)" },
              { value: "power_shell", label: "PowerShell (.ps1)" },
            ]}
          />
          {project.scriptPath && (
            <span
              className="hidden lg:inline-block text-[11px] text-zinc-500 dark:text-zinc-400 font-mono truncate max-w-[260px]"
              title={project.scriptPath}
            >
              {project.scriptPath}
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <Button variant="ghost" size="sm" onClick={() => importScriptAction()}>
            <FileUp className="w-3.5 h-3.5" />
            <span>Import Script</span>
          </Button>
          <Button variant="ghost" size="sm" onClick={triggerFind}>
            <Search className="w-3.5 h-3.5" />
            <span className="hidden sm:inline">Find</span>
          </Button>
          <Button
            variant={wordWrap ? "secondary" : "ghost"}
            size="sm"
            onClick={() => setWordWrap(!wordWrap)}
            title="Toggle Word Wrap"
          >
            <WrapText className="w-3.5 h-3.5" />
            <span className="hidden sm:inline">Wrap</span>
          </Button>
          <Button
            variant={testRunOpen ? "secondary" : "ghost"}
            size="sm"
            onClick={() => setTestRunOpen(!testRunOpen)}
          >
            <Terminal className="w-3.5 h-3.5" />
            <span>Test Run</span>
            {testRunOpen ? (
              <ChevronDown className="w-3 h-3" />
            ) : (
              <ChevronUp className="w-3 h-3" />
            )}
          </Button>
        </div>
      </div>

      {/* Monaco Editor Surface */}
      <div className="flex-1 min-h-0 relative">
        <Editor
          height="100%"
          language={project.scriptType === "power_shell" ? "powershell" : "bat"}
          theme={theme === "dark" ? "vs-dark" : "light"}
          value={project.scriptContent}
          onChange={(val) => updateProject({ scriptContent: val ?? "" })}
          onMount={handleEditorMount}
          options={{
            fontFamily: "JetBrains Mono, Cascadia Code, Consolas, monospace",
            fontSize: 13,
            lineHeight: 21,
            minimap: { enabled: false },
            scrollBeyondLastLine: false,
            wordWrap: wordWrap ? "on" : "off",
            automaticLayout: true,
            tabSize: 2,
            renderLineHighlight: "line",
            padding: { top: 12, bottom: 12 },
            smoothScrolling: true,
          }}
        />
      </div>

      {/* Collapsible Test Run Terminal Drawer */}
      {testRunOpen && (
        <div className="h-56 shrink-0 border-t border-zinc-200 dark:border-zinc-800 bg-zinc-950 text-zinc-200 flex flex-col">
          <div className="h-9 px-3 border-b border-zinc-800/90 flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Terminal className="w-3.5 h-3.5 text-emerald-400" />
              <span className="text-xs font-medium text-zinc-200">
                Test Run Output
              </span>
              {testRunning && <Badge variant="accent">Running</Badge>}
              {!testRunning && testExitCode !== null && (
                <Badge variant={testExitCode === 0 ? "success" : "warning"}>
                  Exit {testExitCode}
                </Badge>
              )}
            </div>

            <div className="flex items-center gap-2">
              <Input
                value={testArgs}
                onChange={(e) => setTestArgs(e.target.value)}
                placeholder='Optional test args (e.g. "hello world" --flag)'
                className="h-6 w-56 sm:w-72 text-[11px] font-mono bg-zinc-900 border-zinc-700 text-zinc-200 placeholder:text-zinc-500"
              />
              {testRunning ? (
                <Button
                  size="sm"
                  variant="danger"
                  onClick={() => stopTestRunAction()}
                >
                  <Square className="w-3 h-3" />
                  <span>Stop</span>
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => startTestRunAction()}
                >
                  <Play className="w-3 h-3 text-emerald-400" />
                  <span>Run</span>
                </Button>
              )}
              <button
                type="button"
                onClick={clearTestLines}
                className="text-zinc-400 hover:text-zinc-200 cursor-pointer"
                title="Clear Output"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => setTestRunOpen(false)}
                className="text-zinc-400 hover:text-zinc-200 cursor-pointer"
                title="Collapse"
              >
                <ChevronDown className="w-4 h-4" />
              </button>
            </div>
          </div>

          <div className="flex-1 overflow-y-auto p-3 font-mono text-[11.5px] leading-relaxed space-y-0.5 select-text">
            {testLines.length === 0 ? (
              <div className="text-zinc-500">
                Press F5 or click Run to test-execute your script with
                %BATSHIFT_DIR% populated.
              </div>
            ) : (
              testLines.map((item) => (
                <div
                  key={item.id}
                  className={cn(
                    "whitespace-pre-wrap break-all",
                    item.stream === "stderr" && "text-red-400",
                    item.stream === "system" && "text-blue-400",
                    item.stream === "stdout" && "text-zinc-200"
                  )}
                >
                  {item.line}
                </div>
              ))
            )}
            <div ref={testEndRef} />
          </div>
        </div>
      )}
    </div>
  );
}
