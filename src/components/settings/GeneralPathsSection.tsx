import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FolderOpen,
  Inbox,
  Loader2,
  Play,
  ShieldCheck,
} from "lucide-react";
import { pickFolder } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import { findInboxFolderConflict } from "../../domain/paths";
import type { InboxMode, ToolStatusView } from "../../types";

const REGION_PRESETS = [
  "USA,World,Europe,Japan,Other",
  "Europe,World,USA,Japan,Other",
  "Japan,World,USA,Europe,Other",
];

interface GeneralPathsSectionProps {
  oneG1rEnabled: boolean;
  oneG1rFilterImports: boolean;
  oneG1rRegionOrder: string;
  sevenZipPath: string;
  chdmanPath: string;
  dolphinToolPath: string;
  inboxFolder: string;
  inboxMode: InboxMode;
  mainRomFolder: string;
  linkedFolders: string[];
  ingesting: boolean;
  onToggle1G1R: (enabled: boolean) => void;
  onToggle1G1RFilterImports: (enabled: boolean) => void;
  onChangeRegionOrder: (value: string) => void;
  onChangeSevenZipPath: (value: string) => void;
  onChangeChdmanPath: (value: string) => void;
  onChangeDolphinToolPath: (value: string) => void;
  onChangeInboxFolder: (value: string) => void;
  onChangeInboxMode: (value: InboxMode) => void;
  onSortInboxNow: () => void;
}

export function GeneralPathsSection({
  oneG1rEnabled,
  oneG1rFilterImports,
  oneG1rRegionOrder,
  sevenZipPath,
  chdmanPath,
  dolphinToolPath,
  inboxFolder,
  inboxMode,
  mainRomFolder,
  linkedFolders,
  ingesting,
  onToggle1G1R,
  onToggle1G1RFilterImports,
  onChangeRegionOrder,
  onChangeSevenZipPath,
  onChangeChdmanPath,
  onChangeDolphinToolPath,
  onChangeInboxFolder,
  onChangeInboxMode,
  onSortInboxNow,
}: GeneralPathsSectionProps) {
  const inboxConflict = useMemo(
    () => findInboxFolderConflict(inboxFolder, mainRomFolder, linkedFolders),
    [inboxFolder, mainRomFolder, linkedFolders]
  );
  const [tools, setTools] = useState<ToolStatusView[]>([]);
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [toolMessage, setToolMessage] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void tauriApi
      .getToolStatuses()
      .then((list) => {
        if (active) setTools(list);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const handleInstall = async (toolId: string) => {
    setInstallingId(toolId);
    setToolMessage(null);
    try {
      const updated = await tauriApi.installTool(toolId);
      setTools(updated);
      const item = updated.find((t) => t.id === toolId);
      if (item?.resolvedPath) {
        if (toolId === "chdman") onChangeChdmanPath(item.resolvedPath);
        if (toolId === "dolphin_tool") onChangeDolphinToolPath(item.resolvedPath);
      }
      setToolMessage(`Installed ${toolId} into data/tools/.`);
    } catch (e) {
      setToolMessage(parseAppError(e).message);
    } finally {
      setInstallingId(null);
    }
  };

  const handleVerify = async (toolId: string) => {
    try {
      const status = await tauriApi.verifyTool(toolId);
      setTools((prev) => prev.map((t) => (t.id === toolId ? status : t)));
      setToolMessage(
        status.installed
          ? `${status.name}: OK (${status.version ?? status.source})`
          : `${status.name}: Missing`
      );
    } catch (e) {
      setToolMessage(parseAppError(e).message);
    }
  };

  const handlePickInbox = async () => {
    const folder = await pickFolder("Select Watched Inbox Folder");
    if (folder) onChangeInboxFolder(folder);
  };

  return (
    <>
      {/* 1G1R */}
      <div className="rounded-2xl border border-border-subtle bg-surface-card p-5 space-y-4">
        <div>
          <h3 className="text-sm font-semibold text-ink-primary">1G1R Mode (One Game, One ROM)</h3>
          <p className="text-xs text-ink-secondary mt-0.5">
            Uses official Logiqx parent-clone graphs when present and falls back to Retool-style
            region/language/revision ranking.
          </p>
        </div>

        <label className="flex items-center gap-3 p-3 rounded-xl bg-surface-elevated border border-border-subtle cursor-pointer">
          <input
            type="checkbox"
            checked={oneG1rEnabled}
            onChange={(e) => onToggle1G1R(e.target.checked)}
            className="rounded border-border-strong accent-indigo-600"
          />
          <span className="text-xs font-medium text-ink-primary">
            Enable 1G1R filtering across Overview, Systems, and What I Need
          </span>
        </label>

        <label
          className={`flex items-start gap-3 p-3 rounded-xl bg-surface-elevated border border-border-subtle ${
            oneG1rEnabled ? "cursor-pointer" : "opacity-50 cursor-not-allowed"
          }`}
        >
          <input
            type="checkbox"
            disabled={!oneG1rEnabled}
            checked={oneG1rFilterImports}
            onChange={(e) => onToggle1G1RFilterImports(e.target.checked)}
            className="mt-0.5 rounded border-border-strong accent-indigo-600"
          />
          <div>
            <div className="text-xs font-medium text-ink-primary">
              Also apply 1G1R filter when importing &amp; copying ROMs
            </div>
            <div className="text-[11px] text-ink-muted mt-0.5">
              Skip non-preferred regions and older revisions during drag-and-drop and folder
              imports.
            </div>
          </div>
        </label>

        <div className="space-y-2">
          <label className="text-xs font-medium text-ink-secondary">
            Region Priority Order (comma-separated)
          </label>
          <input
            type="text"
            value={oneG1rRegionOrder}
            onChange={(e) => onChangeRegionOrder(e.target.value)}
            placeholder="USA,World,Europe,Japan,Other"
            className="w-full px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
          />
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-[11px] text-ink-muted mr-1">Presets:</span>
            {REGION_PRESETS.map((preset) => (
              <button
                key={preset}
                type="button"
                onClick={() => onChangeRegionOrder(preset)}
                className="px-2 py-0.5 rounded bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-[10px] text-ink-secondary cursor-pointer"
              >
                {preset}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Downloads Inbox (Optional) */}
      <div className="rounded-2xl border border-border-subtle bg-surface-card p-5 space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <Inbox className="w-4 h-4 text-indigo-400" />
          <h3 className="text-sm font-semibold text-ink-primary">Downloads Inbox (Optional)</h3>
          {inboxMode === "off" && (
            <span className="px-2 py-0.5 rounded-full bg-surface-elevated border border-border-subtle text-[10px] font-medium text-ink-muted">
              Off by default
            </span>
          )}
        </div>
        <p className="text-xs text-ink-secondary leading-relaxed">
          Watches a separate downloads folder and moves newly arrived verified ROMs into your linked
          console folders—whether those are your existing folders or a WhenInRom-built library.
          Files are never overwritten, and every move can be undone.
        </p>
        <div className="flex items-center gap-2">
          <input
            type="text"
            value={inboxFolder}
            onChange={(e) => onChangeInboxFolder(e.target.value)}
            placeholder="E:\Downloads\ROMs"
            className="flex-1 px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
          />
          <button
            type="button"
            onClick={() => void handlePickInbox()}
            className="px-3 py-2 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer shrink-0"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            Browse
          </button>
          <button
            type="button"
            disabled={!inboxFolder.trim() || inboxConflict !== null || ingesting}
            onClick={onSortInboxNow}
            title="Scan and move verified ROMs currently in this Inbox folder into linked console folders"
            className="px-3 py-2 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/35 disabled:opacity-40 disabled:cursor-not-allowed text-xs font-semibold text-indigo-400 flex items-center gap-1.5 cursor-pointer shrink-0"
          >
            {ingesting ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Play className="w-3.5 h-3.5" />
            )}
            Sort Now
          </button>
        </div>
        {inboxConflict !== null && (
          <div className="px-3 py-2 rounded-lg bg-amber-500/12 border border-amber-500/35 text-amber-400 text-[11px] flex items-start gap-2">
            <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
            <span>
              Overlaps <span className="font-mono">{inboxConflict}</span>. Choose a separate
              downloads folder outside your ROM library.
            </span>
          </div>
        )}
        <div className="grid grid-cols-3 gap-2 text-xs">
          {(
            [
              { id: "off", label: "Off" },
              { id: "notify", label: "Notify & Review" },
              { id: "auto_sort", label: "Auto-Sort Verified" },
            ] as const
          ).map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => onChangeInboxMode(m.id)}
              className={`py-1.5 px-2 rounded-lg border font-medium transition-colors cursor-pointer ${
                inboxMode === m.id
                  ? "bg-indigo-500/15 border-indigo-500/40 text-indigo-400"
                  : "bg-surface-elevated border-border-subtle text-ink-secondary hover:text-ink-primary"
              }`}
            >
              {m.label}
            </button>
          ))}
        </div>
      </div>

      {/* Companion Tools */}
      <div className="rounded-2xl border border-border-subtle bg-surface-card p-5 space-y-4">
        <div>
          <h3 className="text-sm font-semibold text-ink-primary">Companion Tools</h3>
          <p className="text-xs text-ink-secondary mt-0.5">
            Pure-Rust scanning handles .zip, .7z, .chd headers, .rvz headers, and .cso/.zso. Install
            chdman or DolphinTool for deep disc verification &amp; conversion.
          </p>
        </div>

        {tools.length > 0 && (
          <div className="space-y-2">
            {tools.map((tool) => (
              <div
                key={tool.id}
                className="rounded-xl border border-border-subtle bg-surface-elevated p-3 flex items-center justify-between gap-3 text-xs"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-ink-primary">{tool.name}</span>
                    {tool.installed ? (
                      <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-500 text-[10px] font-semibold">
                        <CheckCircle2 className="w-3 h-3" />
                        {tool.source}
                      </span>
                    ) : (
                      <span className="px-1.5 py-0.5 rounded bg-surface-hover text-ink-muted text-[10px] font-semibold">
                        missing
                      </span>
                    )}
                  </div>
                  {tool.resolvedPath && (
                    <p className="text-[11px] font-mono text-ink-muted truncate mt-0.5">
                      {tool.resolvedPath}
                    </p>
                  )}
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  {tool.installed && (
                    <button
                      type="button"
                      onClick={() => void handleVerify(tool.id)}
                      className="px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-ink-secondary hover:text-ink-primary text-[11px] font-medium flex items-center gap-1 cursor-pointer"
                    >
                      <ShieldCheck className="w-3 h-3" />
                      Verify
                    </button>
                  )}
                  {tool.canAutoInstall && (
                    <button
                      type="button"
                      disabled={installingId === tool.id}
                      onClick={() => void handleInstall(tool.id)}
                      className="px-2.5 py-1 rounded-lg bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/30 text-indigo-400 text-[11px] font-semibold flex items-center gap-1 cursor-pointer disabled:opacity-50"
                    >
                      {installingId === tool.id ? (
                        <Loader2 className="w-3 h-3 animate-spin" />
                      ) : (
                        <Download className="w-3 h-3" />
                      )}
                      {tool.installed ? "Reinstall" : "Install"}
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}

        {toolMessage && (
          <p className="text-[11px] text-indigo-400 bg-indigo-500/10 border border-indigo-500/25 rounded-lg px-3 py-2">
            {toolMessage}
          </p>
        )}

        <div className="grid grid-cols-1 gap-3 pt-2 border-t border-border-subtle">
          <div className="space-y-1">
            <label className="text-xs font-medium text-ink-secondary">
              Custom chdman Path (optional)
            </label>
            <input
              type="text"
              value={chdmanPath}
              onChange={(e) => onChangeChdmanPath(e.target.value)}
              placeholder="data\tools\chdman.exe"
              className="w-full px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>
          <div className="space-y-1">
            <label className="text-xs font-medium text-ink-secondary">
              Custom DolphinTool Path (optional)
            </label>
            <input
              type="text"
              value={dolphinToolPath}
              onChange={(e) => onChangeDolphinToolPath(e.target.value)}
              placeholder="data\tools\DolphinTool.exe"
              className="w-full px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>
          <div className="space-y-1">
            <label className="text-xs font-medium text-ink-secondary">
              Custom 7-Zip Path (.rar / fallback)
            </label>
            <input
              type="text"
              value={sevenZipPath}
              onChange={(e) => onChangeSevenZipPath(e.target.value)}
              placeholder="C:\Program Files\7-Zip\7z.exe"
              className="w-full px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>
        </div>
      </div>
    </>
  );
}
