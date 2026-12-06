import { useEffect, useState } from "react";
import { AlertCircle, Copy, ExternalLink } from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import { buildSystemMissingExport, saveTextExport } from "../../domain/exporters";
import { useDebouncedValue } from "../../hooks/useDebouncedValue";
import { useAppContext } from "../../state/context";
import type { RomEntryView, SystemSummary } from "../../types";
import { ContextMenu, type ContextMenuItem } from "../common/ContextMenu";
import { RomTable } from "./RomTable";
import { SystemHeader } from "./SystemHeader";

interface SystemDetailProps {
  system: SystemSummary;
  initialSubcategory?: string;
  initialSearch?: string;
}

export function SystemDetail({ system, initialSubcategory, initialSearch }: SystemDetailProps) {
  const {
    refreshKey,
    isScanning,
    handleLinkFolder,
    handleScanSystem,
    handleRefreshSystemDat,
    handleReplaceSystemDat,
    openRenameModal,
    handleRevealInExplorer,
    handleCopyText,
    pushToast,
  } = useAppContext();

  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [regionFilter, setRegionFilter] = useState<string>(initialSubcategory ?? "all");
  const [classFilter, setClassFilter] = useState<string>("all");
  const [search, setSearch] = useState<string>(initialSearch ?? "");
  const [rowLimit, setRowLimit] = useState<number | null>(500);
  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    rom: RomEntryView;
  } | null>(null);

  const debouncedSearch = useDebouncedValue(search, 200);
  const requestKey = `${system.id}|${system.lastScanned ?? ""}|${refreshKey}|${statusFilter}|${regionFilter}|${classFilter}|${debouncedSearch}|${rowLimit ?? "all"}`;
  const filterResetKey = `${system.id}|${statusFilter}|${regionFilter}|${classFilter}|${debouncedSearch}`;

  const [fetchState, setFetchState] = useState<{
    key: string;
    roms: RomEntryView[];
    error: string | null;
  }>({
    key: "",
    roms: [],
    error: null,
  });

  useEffect(() => {
    let cancelled = false;
    tauriApi
      .getSystemRoms(system.id, statusFilter, debouncedSearch, regionFilter, classFilter, rowLimit)
      .then((data) => {
        if (!cancelled) {
          setFetchState({ key: requestKey, roms: data, error: null });
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setFetchState((prev) => ({
            key: requestKey,
            roms: prev.roms,
            error: parseAppError(e).message,
          }));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [system.id, statusFilter, debouncedSearch, regionFilter, classFilter, rowLimit, requestKey]);

  const loading = fetchState.key !== requestKey;
  const roms = fetchState.roms;
  const fetchError = fetchState.error;

  const hasNonStatusFilters =
    search.trim().length > 0 || regionFilter !== "all" || classFilter !== "all";
  const hasAnyFilters = statusFilter !== "all" || hasNonStatusFilters;

  const clearFilters = () => {
    setStatusFilter("all");
    setRegionFilter("all");
    setClassFilter("all");
    setSearch("");
    setRowLimit(500);
  };

  const handleExportMissing = async () => {
    try {
      const missing = await tauriApi.getSystemRoms(
        system.id,
        "missing",
        debouncedSearch,
        regionFilter,
        classFilter,
        null
      );
      const { defaultFileName, content } = buildSystemMissingExport(system.name, missing);
      const savedPath = await saveTextExport(
        defaultFileName,
        content,
        `Export Missing ROMs — ${system.name}`
      );
      if (savedPath) {
        pushToast(`Exported ${missing.length.toLocaleString()} missing ROMs.`, "info");
      }
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  return (
    <div className="h-full flex flex-col">
      <SystemHeader
        system={system}
        isScanning={isScanning}
        statusFilter={statusFilter}
        regionFilter={regionFilter}
        classFilter={classFilter}
        search={search}
        onStatusChange={(next) => {
          setStatusFilter(next);
          setRowLimit(500);
        }}
        onRegionChange={(next) => {
          setRegionFilter(next);
          setRowLimit(500);
        }}
        onClassChange={(next) => {
          setClassFilter(next);
          setRowLimit(500);
        }}
        onSearchChange={(next) => {
          setSearch(next);
          setRowLimit(500);
        }}
        onLinkFolder={() => void handleLinkFolder(system.id)}
        onScanSystem={() => void handleScanSystem(system.id)}
        onRefreshDat={() => void handleRefreshSystemDat(system.id)}
        onReplaceDat={() => void handleReplaceSystemDat(system.id)}
        onRenameMatched={() => void openRenameModal(system.id)}
        onExportMissing={() => void handleExportMissing()}
      />

      {fetchError && (
        <div className="px-6 py-2 bg-rose-950/70 border-b border-rose-800/60 text-rose-200 text-xs flex items-center gap-2">
          <AlertCircle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
          <span>Failed to load ROMs: {fetchError}</span>
        </div>
      )}

      <RomTable
        system={system}
        roms={roms}
        loading={loading}
        resetKey={filterResetKey}
        statusFilter={statusFilter}
        hasNonStatusFilters={hasNonStatusFilters}
        hasAnyFilters={hasAnyFilters}
        rowLimit={rowLimit}
        onLoadMore={() => setRowLimit((c) => (c ?? 500) + 500)}
        onLoadAll={() => setRowLimit(null)}
        onClearFilters={clearFilters}
        onLinkFolder={() => void handleLinkFolder(system.id)}
        onRevealPath={(path) => void handleRevealInExplorer(path)}
        onCopyText={(text, label) => void handleCopyText(text, label)}
        onRowContextMenu={(x, y, rom) => setCtxMenu({ x, y, rom })}
      />

      <ContextMenu
        position={ctxMenu ? { x: ctxMenu.x, y: ctxMenu.y } : null}
        onClose={() => setCtxMenu(null)}
        items={
          ctxMenu
            ? ([
                ...(ctxMenu.rom.matchedFilePath
                  ? [
                      {
                        label: "Reveal in Explorer",
                        icon: <ExternalLink className="w-3.5 h-3.5" />,
                        onClick: () => void handleRevealInExplorer(ctxMenu.rom.matchedFilePath!),
                      },
                    ]
                  : []),
                {
                  label: "Copy Game Name",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  dividerBefore: Boolean(ctxMenu.rom.matchedFilePath),
                  onClick: () => void handleCopyText(ctxMenu.rom.gameName, "game name"),
                },
                {
                  label: "Copy ROM Filename",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  onClick: () => void handleCopyText(ctxMenu.rom.romName, "ROM filename"),
                },
                ...(ctxMenu.rom.crc
                  ? [
                      {
                        label: "Copy CRC32",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => void handleCopyText(ctxMenu.rom.crc!.toUpperCase(), "CRC32"),
                      },
                    ]
                  : []),
                ...(ctxMenu.rom.sha1
                  ? [
                      {
                        label: "Copy SHA1",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => void handleCopyText(ctxMenu.rom.sha1!.toUpperCase(), "SHA1"),
                      },
                    ]
                  : []),
              ] satisfies ContextMenuItem[])
            : []
        }
      />
    </div>
  );
}
