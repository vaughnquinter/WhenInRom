import { useState } from "react";
import { Download, FolderOpen, PackageOpen, Plus, RefreshCw } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import type { DatUpdateCheckResult } from "../../types";

interface DatManagementSectionProps {
  isScanning: boolean;
  datUpdateFrequency: "manual" | "weekly" | "startup";
  onChangeDatUpdateFrequency: (value: "manual" | "weekly" | "startup") => void;
  onOpenPreload: () => void;
  onImportDats: () => void;
  onImportDatPackZip: () => void;
  onImportDatPackFolder: () => void;
  onRefreshAllDats: () => void;
}

export function DatManagementSection({
  isScanning,
  datUpdateFrequency,
  onChangeDatUpdateFrequency,
  onOpenPreload,
  onImportDats,
  onImportDatPackZip,
  onImportDatPackFolder,
  onRefreshAllDats,
}: DatManagementSectionProps) {
  const [checking, setChecking] = useState(false);
  const [checkResult, setCheckResult] = useState<DatUpdateCheckResult | null>(null);
  const [checkError, setCheckError] = useState<string | null>(null);

  const handleCheckUpdates = async () => {
    setChecking(true);
    setCheckError(null);
    try {
      const res = await tauriApi.checkDatUpdates(true);
      setCheckResult(res);
    } catch (e) {
      setCheckError(parseAppError(e).message);
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="rounded-2xl border border-border-subtle bg-surface-card p-6 space-y-4">
      <div>
        <h3 className="text-sm font-semibold text-ink-primary">DAT Setup &amp; Management</h3>
        <p className="text-xs text-ink-secondary mt-1">
          Preloaded DATs come from <span className="text-ink-primary">libretro-database</span>,
          which is convenient for quick setup but can lag behind official No-Intro and Redump
          releases. For the latest preservation sets, import a DAT pack or local{" "}
          <code className="text-ink-primary">.dat</code> /{" "}
          <code className="text-ink-primary">.xml</code> files below.
        </p>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
        <button
          type="button"
          disabled={isScanning}
          onClick={onOpenPreload}
          className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
            <Download className="w-3.5 h-3.5 text-indigo-400" />
            Preload Catalog DATs
          </div>
          <p className="text-[11px] text-ink-muted">
            Download No-Intro &amp; Redump DATs with 4-way ETag-cached concurrency.
          </p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onImportDats}
          className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
            <Plus className="w-3.5 h-3.5 text-indigo-400" />
            Import Local DAT(s)
          </div>
          <p className="text-[11px] text-ink-muted">
            Load individual .dat or .xml files from disk.
          </p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onImportDatPackZip}
          className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
            <PackageOpen className="w-3.5 h-3.5 text-indigo-400" />
            Import DAT Pack (.zip)
          </div>
          <p className="text-[11px] text-ink-muted">
            Batch-import an official No-Intro or Redump .zip pack.
          </p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onImportDatPackFolder}
          className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
            <FolderOpen className="w-3.5 h-3.5 text-indigo-400" />
            Import DAT Folder
          </div>
          <p className="text-[11px] text-ink-muted">
            Import all .dat and .xml files from a folder.
          </p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onRefreshAllDats}
          className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer sm:col-span-2 lg:col-span-2"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
            <RefreshCw
              className={`w-3.5 h-3.5 text-indigo-400 ${isScanning ? "animate-spin" : ""}`}
            />
            Refresh All Catalog DATs
          </div>
          <p className="text-[11px] text-ink-muted">
            Re-checks upstream DATs using HTTP ETag / 304 and only re-scans changed systems.
          </p>
        </button>
      </div>

      <div className="pt-3 border-t border-border-subtle flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2 text-xs">
          <label className="text-ink-secondary">Auto-check DAT updates:</label>
          <select
            value={datUpdateFrequency}
            onChange={(e) =>
              onChangeDatUpdateFrequency(e.target.value as "manual" | "weekly" | "startup")
            }
            className="px-2.5 py-1 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
          >
            <option value="manual">Manual only</option>
            <option value="weekly">Weekly</option>
            <option value="startup">On startup</option>
          </select>
        </div>

        <button
          type="button"
          disabled={checking || isScanning}
          onClick={() => void handleCheckUpdates()}
          className="px-3 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer disabled:opacity-40"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`} />
          Check for Updates Now
        </button>
      </div>

      {checkError && <p className="text-xs text-rose-500">{checkError}</p>}
      {checkResult && (
        <div className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-secondary flex flex-wrap items-center justify-between gap-2">
          <span>
            Checked {checkResult.checkedCount} DAT(s): {checkResult.outdatedSystems.length}{" "}
            update(s) available, {checkResult.upToDateCount} up to date.
          </span>
          {checkResult.outdatedSystems.length > 0 && (
            <button
              type="button"
              onClick={onRefreshAllDats}
              className="text-indigo-400 hover:text-indigo-300 font-medium cursor-pointer"
            >
              Refresh All
            </button>
          )}
        </div>
      )}
    </div>
  );
}
