import { Download, FolderOpen, PackageOpen, Plus, RefreshCw } from "lucide-react";

interface DatManagementSectionProps {
  isScanning: boolean;
  onOpenPreload: () => void;
  onImportDats: () => void;
  onImportDatPackZip: () => void;
  onImportDatPackFolder: () => void;
  onRefreshAllDats: () => void;
}

export function DatManagementSection({
  isScanning,
  onOpenPreload,
  onImportDats,
  onImportDatPackZip,
  onImportDatPackFolder,
  onRefreshAllDats,
}: DatManagementSectionProps) {
  return (
    <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
      <div>
        <h3 className="text-sm font-semibold text-zinc-200">DAT Setup &amp; Management</h3>
        <p className="text-xs text-zinc-400 mt-1">
          Preloaded DATs come from <span className="text-zinc-300">libretro-database</span>, which
          is convenient for quick setup but can lag behind official No-Intro and Redump releases.
          For the latest preservation sets, import a DAT pack or local{" "}
          <code className="text-zinc-300">.dat</code> / <code className="text-zinc-300">.xml</code>{" "}
          files below.
        </p>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
        <button
          type="button"
          disabled={isScanning}
          onClick={onOpenPreload}
          className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
            <Download className="w-3.5 h-3.5 text-indigo-400" />
            Preload Catalog DATs
          </div>
          <p className="text-[11px] text-zinc-500">
            Download No-Intro &amp; Redump DATs from libretro-database.
          </p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onImportDats}
          className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
            <Plus className="w-3.5 h-3.5 text-indigo-400" />
            Import Local DAT(s)
          </div>
          <p className="text-[11px] text-zinc-500">Load individual .dat or .xml files from disk.</p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onImportDatPackZip}
          className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
            <PackageOpen className="w-3.5 h-3.5 text-indigo-400" />
            Import DAT Pack (.zip)
          </div>
          <p className="text-[11px] text-zinc-500">
            Batch-import an official No-Intro or Redump .zip pack.
          </p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onImportDatPackFolder}
          className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
            <FolderOpen className="w-3.5 h-3.5 text-indigo-400" />
            Import DAT Folder
          </div>
          <p className="text-[11px] text-zinc-500">Import all .dat and .xml files from a folder.</p>
        </button>

        <button
          type="button"
          disabled={isScanning}
          onClick={onRefreshAllDats}
          className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer sm:col-span-2 lg:col-span-2"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
            <RefreshCw
              className={`w-3.5 h-3.5 text-indigo-400 ${isScanning ? "animate-spin" : ""}`}
            />
            Refresh All Catalog DATs
          </div>
          <p className="text-[11px] text-zinc-500">
            Re-download fresh DATs from libretro-database for all catalog systems and re-scan.
          </p>
        </button>
      </div>
    </div>
  );
}
