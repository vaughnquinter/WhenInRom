import { useEffect, useState } from "react";
import { Download, Search, Copy, Check, ExternalLink, CheckCircle2 } from "lucide-react";
import { api, formatBytes } from "../api";
import { parseAppError } from "../api/tauri";
import { buildAllMissingExport, saveTextExport } from "../domain/exporters";
import type { RomEntryView } from "../types";
import { StatusBadge } from "./SystemDetail";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { useVirtualRows } from "../hooks/useVirtualRows";

const REGIONS = [
  "all",
  "USA",
  "Europe",
  "Japan",
  "World",
  "Other Regions",
];

export function MissingTracker({
  refreshKey,
  onOpenSystem,
  onNotify,
}: {
  refreshKey: number;
  onOpenSystem?: (systemId: number) => void;
  onNotify?: (message: string) => void;
}) {
  const [roms, setRoms] = useState<RomEntryView[]>([]);
  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    rom: RomEntryView;
  } | null>(null);
  const { scrollRef, startIdx, endIdx, topPad, bottomPad } = useVirtualRows({
    totalCount: roms.length,
    rowHeight: 46,
  });
  const visibleRoms = roms.slice(startIdx, endIdx);
  const [search, setSearch] = useState("");
  const [region, setRegion] = useState("all");
  const [rowLimit, setRowLimit] = useState<number | null>(500);
  const [loading, setLoading] = useState(false);
  const [copiedId, setCopiedId] = useState<number | null>(null);
  const hasFilters = search.trim().length > 0 || region !== "all";

  useEffect(() => {
    setRowLimit(500);
  }, [search, region, refreshKey]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .getAllMissingRoms(search, region, rowLimit)
      .then((data) => {
        if (!cancelled) setRoms(data);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [search, region, refreshKey, rowLimit]);

  const handleCopy = (id: number, text: string) => {
    navigator.clipboard.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1500);
  };

  const handleExport = async () => {
    try {
      const allMissing = await api.getAllMissingRoms(search, region, null);
      const { defaultFileName, content } = buildAllMissingExport(allMissing);
      const savedPath = await saveTextExport(
        defaultFileName,
        content,
        "Export Missing ROMs"
      );
      if (savedPath) {
        onNotify?.(`Exported ${allMissing.length.toLocaleString()} missing ROMs.`);
      }
    } catch (e) {
      onNotify?.(parseAppError(e).message);
    }
  };

  return (
    <div className="h-full flex flex-col">
      <div className="px-8 py-6 border-b border-zinc-800/80 bg-zinc-950/60 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold tracking-tight text-zinc-100">
            What I Need
          </h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            Missing and mismatched ROMs across all imported systems
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={region}
            onChange={(e) => setRegion(e.target.value)}
            className="px-3 py-1.5 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-200 focus:outline-none focus:border-indigo-500"
          >
            {REGIONS.map((r) => (
              <option key={r} value={r}>
                {r === "all" ? "All Regions" : r}
              </option>
            ))}
          </select>

          <div className="relative">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter by game or system..."
              className="pl-8 pr-3 py-1.5 w-64 rounded-lg bg-zinc-900 border border-zinc-800 text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-indigo-500"
            />
          </div>

          <button
            onClick={handleExport}
            disabled={roms.length === 0}
            className="px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 disabled:opacity-40 text-xs font-medium text-zinc-200 flex items-center gap-1.5 transition-colors cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" />
            Export List
          </button>
        </div>
      </div>

      <div ref={scrollRef} className="flex-1 overflow-auto">
        <table className="w-full text-left border-collapse">
          <thead className="sticky top-0 bg-zinc-950/95 backdrop-blur border-b border-zinc-800 text-[11px] font-semibold uppercase tracking-wider text-zinc-500 z-10">
            <tr>
              <th className="py-3 pl-8 pr-4 w-28">Status</th>
              <th className="py-3 px-4 w-56">System</th>
              <th className="py-3 px-4">Game / ROM</th>
              <th className="py-3 px-4 w-28">Region</th>
              <th className="py-3 px-4 w-24 text-right">Size</th>
              <th className="py-3 pl-4 pr-8 w-36">Expected CRC32</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-zinc-800/50 text-xs">
            {loading && roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-12 text-center text-zinc-500">
                  Loading missing ROMs...
                </td>
              </tr>
            ) : roms.length === 0 ? (
              <tr>
                <td colSpan={6} className="py-14 px-8 text-center">
                  {hasFilters ? (
                    <div className="inline-flex flex-col items-center gap-2.5">
                      <Search className="w-6 h-6 text-zinc-600" />
                      <p className="text-xs text-zinc-400">
                        No missing ROMs match the current filters.
                      </p>
                      <button
                        onClick={() => {
                          setSearch("");
                          setRegion("all");
                        }}
                        className="px-3 py-1.5 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-300 transition-colors cursor-pointer"
                      >
                        Clear Filters
                      </button>
                    </div>
                  ) : (
                    <div className="inline-flex flex-col items-center gap-2">
                      <CheckCircle2 className="w-7 h-7 text-emerald-400" />
                      <p className="text-sm font-medium text-zinc-200">
                        Nothing Missing!
                      </p>
                      <p className="text-xs text-zinc-500">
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
                {visibleRoms.map((rom) => (
                <tr
                  key={rom.id}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setCtxMenu({ x: e.clientX, y: e.clientY, rom });
                  }}
                  className="hover:bg-zinc-900/50 transition-colors"
                >
                  <td className="py-2.5 pl-8 pr-4">
                    <StatusBadge status={rom.status} />
                  </td>
                  <td className="py-2.5 px-4 text-zinc-400 truncate max-w-[220px]">
                    {rom.systemName}
                  </td>
                  <td className="py-2.5 px-4 font-medium text-zinc-100">
                    <button
                      onClick={() => handleCopy(rom.id, rom.gameName)}
                      className="text-left hover:text-indigo-400 inline-flex items-center gap-1.5 cursor-pointer"
                      title="Copy game name"
                    >
                      {rom.gameName}
                      {copiedId === rom.id ? (
                        <Check className="w-3 h-3 text-emerald-400" />
                      ) : (
                        <Copy className="w-3 h-3 opacity-30" />
                      )}
                    </button>
                  </td>
                  <td className="py-2.5 px-4">
                    <span className="px-2 py-0.5 rounded bg-zinc-900 border border-zinc-800 text-[11px] text-zinc-300">
                      {rom.region}
                    </span>
                  </td>
                  <td className="py-2.5 px-4 text-right tabular-nums text-zinc-400">
                    {formatBytes(rom.size)}
                  </td>
                  <td className="py-2.5 pl-4 pr-8 font-mono text-[11px] text-zinc-400">
                    {rom.crc ? rom.crc.toUpperCase() : "—"}
                  </td>
                </tr>
              ))}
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
          <div className="py-4 px-8 border-t border-zinc-800/60 flex items-center justify-center gap-3">
            <button
              onClick={() => setRowLimit((c) => (c ?? 500) + 500)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
            >
              Load 500 more (showing {roms.length.toLocaleString()})
            </button>
            <button
              onClick={() => setRowLimit(null)}
              className="px-4 py-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-xs font-medium text-zinc-400 hover:text-zinc-200 transition-colors cursor-pointer"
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
                ...(onOpenSystem
                  ? [
                      {
                        label: `Open ${ctxMenu.rom.systemName}`,
                        icon: <ExternalLink className="w-3.5 h-3.5" />,
                        onClick: () => onOpenSystem(ctxMenu.rom.systemId),
                      },
                    ]
                  : []),
                {
                  label: "Copy Game Name",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  dividerBefore: Boolean(onOpenSystem),
                  onClick: () => {
                    navigator.clipboard.writeText(ctxMenu.rom.gameName);
                    onNotify?.("Copied game name to clipboard.");
                  },
                },
                {
                  label: "Copy ROM Filename",
                  icon: <Copy className="w-3.5 h-3.5" />,
                  onClick: () => {
                    navigator.clipboard.writeText(ctxMenu.rom.romName);
                    onNotify?.("Copied ROM filename to clipboard.");
                  },
                },
                ...(ctxMenu.rom.crc
                  ? [
                      {
                        label: "Copy CRC32",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => {
                          navigator.clipboard.writeText(
                            ctxMenu.rom.crc!.toUpperCase()
                          );
                          onNotify?.("Copied CRC32 to clipboard.");
                        },
                      },
                    ]
                  : []),
                ...(ctxMenu.rom.sha1
                  ? [
                      {
                        label: "Copy SHA1",
                        icon: <Copy className="w-3.5 h-3.5" />,
                        onClick: () => {
                          navigator.clipboard.writeText(
                            ctxMenu.rom.sha1!.toUpperCase()
                          );
                          onNotify?.("Copied SHA1 to clipboard.");
                        },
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
