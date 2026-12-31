import { useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  Search,
} from "lucide-react";
import { parseAppError, tauriApi } from "../../api/tauri";
import { buildAllMissingExport, saveTextExport } from "../../domain/exporters";
import { formatBytes } from "../../domain/formatters";
import { describeRomMismatch } from "../../domain/mismatch";
import { useDebouncedValue } from "../../hooks/useDebouncedValue";
import { useVirtualRows } from "../../hooks/useVirtualRows";
import { useAppContext } from "../../state/context";
import type { RomEntryView } from "../../types";
import { StatusBadge } from "../common/Badges";
import { ContextMenu, type ContextMenuItem } from "../common/ContextMenu";

const REGIONS = ["all", "USA", "Europe", "Japan", "World", "Other Regions"];

interface MissingTrackerProps {
  embedded?: boolean;
}

export function MissingTracker({ embedded = false }: MissingTrackerProps) {
  const { refreshKey, setActiveTab, handleCopyText, pushToast } = useAppContext();

  const [search, setSearch] = useState("");
  const [region, setRegion] = useState("all");
  const [rowLimit, setRowLimit] = useState<number | null>(500);
  const [copiedId, setCopiedId] = useState<number | null>(null);
  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    rom: RomEntryView;
  } | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const debouncedSearch = useDebouncedValue(search, 200);
  const requestKey = `${refreshKey}|${region}|${debouncedSearch}|${rowLimit ?? "all"}`;
  const filterResetKey = `${refreshKey}|${region}|${debouncedSearch}`;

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
      .getAllMissingRoms(debouncedSearch, region, rowLimit)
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
  }, [debouncedSearch, region, rowLimit, requestKey]);

  const loading = fetchState.key !== requestKey;
  const roms = fetchState.roms;
  const fetchError = fetchState.error;
  const hasFilters = search.trim().length > 0 || region !== "all";

  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: roms.length,
    rowHeight: 46,
    resetKey: filterResetKey,
  });
  const visibleRoms = roms.slice(startIdx, endIdx);

  const handleCopy = (id: number, text: string) => {
    void handleCopyText(text);
    setCopiedId(id);
    if (copyTimerRef.current !== null) {
      window.clearTimeout(copyTimerRef.current);
    }
    copyTimerRef.current = window.setTimeout(() => {
      copyTimerRef.current = null;
      setCopiedId(null);
    }, 1500);
  };

  const handleExport = async () => {
    try {
      const allMissing = await tauriApi.getAllMissingRoms(debouncedSearch, region, null);
      const { defaultFileName, content } = buildAllMissingExport(allMissing);
      const savedPath = await saveTextExport(defaultFileName, content, "Export Missing ROMs");
      if (savedPath) {
        pushToast(`Exported ${allMissing.length.toLocaleString()} missing ROMs.`, "info");
      }
    } catch (e) {
      pushToast(parseAppError(e).message, "error");
    }
  };

  const toolbarControls = (
    <div className="flex flex-wrap items-center gap-2">
      <select
        value={region}
        onChange={(e) => {
          setRegion(e.target.value);
          setRowLimit(500);
        }}
        className="px-3 py-1.5 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
      >
        {REGIONS.map((r) => (
          <option key={r} value={r}>
            {r === "all" ? "All Regions" : r}
          </option>
        ))}
      </select>

      <div className="relative">
        <Search className="w-3.5 h-3.5 text-ink-muted absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
        <input
          type="text"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setRowLimit(500);
          }}
          placeholder="Filter by game or console..."
          className="pl-8 pr-3 py-1.5 w-60 rounded-lg bg-surface-card border border-border-subtle text-xs text-ink-primary placeholder:text-ink-muted focus:outline-none focus:border-indigo-500"
        />
      </div>

      <button
        type="button"
        onClick={() => void handleExport()}
        disabled={roms.length === 0}
        className="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-xs font-medium text-ink-primary flex items-center gap-1.5 transition-colors cursor-pointer"
      >
        <Download className="w-3.5 h-3.5 text-ink-secondary" />
        Export List
      </button>
    </div>
  );

  return (
    <div className="h-full flex flex-col">
      {embedded ? (
        <div className="px-6 py-3 border-b border-border-subtle bg-surface-base/60 flex flex-wrap items-center justify-between gap-3 shrink-0">
          <p className="text-xs text-ink-muted tabular-nums">
            Showing {roms.length.toLocaleString()} missing or mismatched ROM
            {roms.length === 1 ? "" : "s"}
          </p>
          {toolbarControls}
        </div>
      ) : (
        <div className="px-6 lg:px-8 py-5 border-b border-border-subtle bg-surface-elevated/60 flex flex-wrap items-center justify-between gap-4 shrink-0">
          <div>
            <h2 className="text-xl font-semibold tracking-tight text-ink-primary">What I Need</h2>
            <p className="text-xs text-ink-secondary mt-0.5">
              Missing and mismatched ROMs across all imported systems
            </p>
          </div>
          {toolbarControls}
        </div>
      )}

      {fetchError && (
        <div className="px-6 py-2 bg-rose-500/10 border-b border-rose-500/30 text-rose-500 text-xs flex items-center gap-2">
          <AlertCircle className="w-3.5 h-3.5 shrink-0" />
          <span>Failed to load missing ROMs: {fetchError}</span>
        </div>
      )}

      <div ref={scrollRef} className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-surface-base/95 backdrop-blur border-b border-border-subtle text-[11px] font-semibold uppercase tracking-wider text-ink-muted z-10">
            <tr>
              <th className="py-2.5 pl-6 pr-4 w-28">Status</th>
              <th className="py-2.5 px-4 w-56">Console</th>
              <th className="py-2.5 px-4">Game / ROM</th>
              <th className="py-2.5 px-4 w-28">Region</th>
              <th className="py-2.5 px-4 w-24 text-right">Size</th>
              <th className="py-2.5 pl-4 pr-6 w-36">Expected CRC32</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border-subtle text-xs">
            {loading && roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-ink-muted">
                  Loading missing ROMs...
                </td>
              </tr>
            ) : roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-14 px-8 text-center">
                  {hasFilters ? (
                    <div className="inline-flex flex-col items-center gap-2.5">
                      <Search className="w-6 h-6 text-ink-muted" />
                      <p className="text-xs text-ink-secondary">
                        No missing ROMs match the current filters.
                      </p>
                      <button
                        type="button"
                        onClick={() => {
                          setSearch("");
                          setRegion("all");
                          setRowLimit(500);
                        }}
                        className="px-3 py-1.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary transition-colors cursor-pointer"
                      >
                        Clear Filters
                      </button>
                    </div>
                  ) : (
                    <div className="inline-flex flex-col items-center gap-2">
                      <CheckCircle2 className="w-7 h-7 text-emerald-500" />
                      <p className="text-sm font-medium text-ink-primary">Nothing Missing!</p>
                      <p className="text-xs text-ink-muted">
                        Every ROM in your tracked systems is verified.
                      </p>
                    </div>
                  )}
                </td>
              </tr>
            ) : (
              <>
                {topPad > 0 && (
                  <tr style={{ height: topPad }} aria-hidden="true">
                    <td colSpan={6} />
                  </tr>
                )}
                {visibleRoms.map((rom) => {
                  const diagnosis = describeRomMismatch(rom);
                  const badgeReason =
                    diagnosis?.severity === "unverified"
                      ? (rom.mismatchReason ?? "unhashed_format")
                      : rom.mismatchReason;
                  return (
                    <tr
                      key={rom.id}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        setCtxMenu({ x: e.clientX, y: e.clientY, rom });
                      }}
                      className="hover:bg-surface-hover/60 transition-colors"
                    >
                      <td className="py-2.5 pl-6 pr-4">
                        <StatusBadge
                          status={rom.status}
                          mismatchReason={badgeReason}
                          matchMethod={rom.matchMethod}
                          tooltip={diagnosis?.headline}
                        />
                      </td>
                      <td className="py-2.5 px-4 text-ink-secondary truncate max-w-[220px]">
                        {rom.systemName}
                      </td>
                      <td className="py-2.5 px-4 font-medium text-ink-primary">
                        <button
                          type="button"
                          onClick={() => handleCopy(rom.id, rom.gameName)}
                          className="text-left hover:text-indigo-400 inline-flex items-center gap-1.5 cursor-pointer"
                          title="Copy game name"
                        >
                          {rom.gameName}
                          {copiedId === rom.id ? (
                            <Check className="w-3 h-3 text-emerald-500" />
                          ) : (
                            <Copy className="w-3 h-3 opacity-30" />
                          )}
                        </button>
                        {diagnosis && (
                          <div
                            className={`text-[10px] leading-tight font-normal truncate max-w-[360px] ${
                              diagnosis.severity === "unverified"
                                ? "text-indigo-400/90"
                                : "text-rose-500/90"
                            }`}
                            title={diagnosis.explanation}
                          >
                            {diagnosis.headline}
                          </div>
                        )}
                      </td>
                      <td className="py-2.5 px-4">
                        <span className="px-2 py-0.5 rounded bg-surface-card border border-border-subtle text-[11px] text-ink-secondary">
                          {rom.region}
                        </span>
                      </td>
                      <td className="py-2.5 px-4 text-right tabular-nums text-ink-secondary">
                        {formatBytes(rom.size)}
                      </td>
                      <td className="py-2.5 pl-4 pr-6 font-mono text-[11px] text-ink-secondary">
                        <div>{rom.crc ? rom.crc.toUpperCase() : "—"}</div>
                        {rom.status === "bad_hash" && (
                          <div
                            className={`text-[10px] leading-tight ${
                              rom.matchedCrc
                                ? "text-rose-500/90"
                                : "text-ink-muted font-sans italic"
                            }`}
                          >
                            {rom.matchedCrc ? `Got ${rom.matchedCrc.toUpperCase()}` : "Not hashed"}
                          </div>
                        )}
                      </td>
                    </tr>
                  );
                })}
                {bottomPad > 0 && (
                  <tr style={{ height: bottomPad }} aria-hidden="true">
                    <td colSpan={6} />
                  </tr>
                )}
              </>
            )}
          </tbody>
        </table>

        {rowLimit !== null && roms.length >= rowLimit && (
          <div className="py-4 px-6 border-t border-border-subtle flex items-center justify-center gap-3">
            <button
              type="button"
              onClick={() => setRowLimit((c) => (c ?? 500) + 500)}
              className="px-4 py-2 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary transition-colors cursor-pointer"
            >
              Load 500 more (showing {roms.length.toLocaleString()})
            </button>
            <button
              type="button"
              onClick={() => setRowLimit(null)}
              className="px-4 py-2 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-secondary hover:text-ink-primary transition-colors cursor-pointer"
            >
              Load all
            </button>
          </div>
        )}
      </div>

      <ContextMenu
        position={ctxMenu ? { x: ctxMenu.x, y: ctxMenu.y } : null}
        onClose={() => setCtxMenu(null)}
        items={
          ctxMenu
            ? ([
                {
                  label: `Open ${ctxMenu.rom.systemName}`,
                  icon: <ExternalLink className="w-3.5 h-3.5" />,
                  onClick: () =>
                    setActiveTab({
                      kind: "system",
                      systemId: ctxMenu.rom.systemId,
                    }),
                },
                {
                  label: "Copy Game Name",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  dividerBefore: true,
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
                ...(ctxMenu.rom.matchedCrc
                  ? [
                      {
                        label: "Copy On-Disk CRC32",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        dividerBefore: true,
                        onClick: () =>
                          void handleCopyText(
                            ctxMenu.rom.matchedCrc!.toUpperCase(),
                            "on-disk CRC32"
                          ),
                      },
                    ]
                  : []),
                ...(ctxMenu.rom.matchedSha1
                  ? [
                      {
                        label: "Copy On-Disk SHA1",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () =>
                          void handleCopyText(
                            ctxMenu.rom.matchedSha1!.toUpperCase(),
                            "on-disk SHA1"
                          ),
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
