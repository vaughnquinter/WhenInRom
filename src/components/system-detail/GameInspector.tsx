import { useEffect, useState } from "react";
import {
  AlertTriangle,
  Check,
  Clock,
  Copy,
  Cpu,
  Database,
  Disc,
  ExternalLink,
  FolderOpen,
  HardDrive,
  Heart,
  HelpCircle,
  Image,
  Play,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Trophy,
  X,
} from "lucide-react";
import { pickExecutable } from "../../api/dialogs";
import { parseAppError, tauriApi, toAssetUrl } from "../../api/tauri";
import { formatBytes, formatDuration } from "../../domain/formatters";
import { describeRomMismatch } from "../../domain/mismatch";
import { getSystemVisual } from "../../domain/systemVisuals";
import type { CollectionView, GameDetailView, SystemSummary } from "../../types";
import { ClassificationBadge, StatusBadge } from "../common/Badges";
import { ConsoleIcon } from "../common/ConsoleIcon";
import { Drawer } from "../common/Drawer";

type InspectorTab = "overview" | "files" | "versions";

interface GameInspectorProps {
  gameId: number | null;
  system: SystemSummary;
  onClose: () => void;
  onSelectGame: (gameId: number) => void;
  onConvertGame: (gameId: number) => void;
  onTrashGame: (gameId: number) => void;
  onRevealPath: (path: string) => void;
  onCopyText: (text: string, label?: string) => void;
  onToast: (message: string, tone: "success" | "info" | "error") => void;
  onGameUpdated?: () => void;
}

export function GameInspector({
  gameId,
  system,
  onClose,
  onSelectGame,
  onConvertGame,
  onTrashGame,
  onRevealPath,
  onCopyText,
  onToast,
  onGameUpdated,
}: GameInspectorProps) {
  return (
    <Drawer
      open={gameId !== null}
      onClose={onClose}
      title="Game Inspector"
      subtitle={system.name}
      widthClass="w-full max-w-xl"
    >
      {gameId !== null && (
        <GameInspectorContent
          key={gameId}
          gameId={gameId}
          system={system}
          onSelectGame={onSelectGame}
          onConvertGame={onConvertGame}
          onTrashGame={onTrashGame}
          onRevealPath={onRevealPath}
          onCopyText={onCopyText}
          onToast={onToast}
          onGameUpdated={onGameUpdated}
        />
      )}
    </Drawer>
  );
}

function GameInspectorContent({
  gameId,
  system,
  onSelectGame,
  onConvertGame,
  onTrashGame,
  onRevealPath,
  onCopyText,
  onToast,
  onGameUpdated,
}: Omit<GameInspectorProps, "onClose"> & { gameId: number }) {
  const [detail, setDetail] = useState<GameDetailView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<InspectorTab>("overview");
  const [verifying, setVerifying] = useState(false);
  const [fetchingCover, setFetchingCover] = useState(false);
  const [fetchingMeta, setFetchingMeta] = useState(false);
  const [collections, setCollections] = useState<CollectionView[]>([]);
  const [lightboxShot, setLightboxShot] = useState<string | null>(null);
  const [coverBroken, setCoverBroken] = useState(false);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    if (typeof tauriApi.listCollections === "function") {
      void tauriApi
        .listCollections()
        .then((list) => {
          if (active) setCollections(list.filter((c) => c.kind === "custom"));
        })
        .catch(() => {});
    }
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    void tauriApi
      .getGameDetail(gameId)
      .then(async (data) => {
        if (!active) return;
        setDetail(data);
        if (
          !data.game.boxartPath &&
          data.game.boxartStatus === "pending" &&
          typeof tauriApi.getSettings === "function"
        ) {
          try {
            const settings = await tauriApi.getSettings();
            if (active && settings.autoFetchBoxart) {
              const path = await tauriApi.fetchGameBoxart(gameId);
              if (active && path) {
                setDetail((prev) =>
                  prev
                    ? {
                        ...prev,
                        game: { ...prev.game, boxartStatus: "cached", boxartPath: path },
                      }
                    : prev
                );
              }
            }
          } catch {
            // Ignore optional auto-fetch errors
          }
        }
      })
      .catch((e) => {
        if (active) setError(parseAppError(e).message);
      });
    return () => {
      active = false;
    };
  }, [gameId]);

  const handleCopy = (key: string, val: string, label: string) => {
    onCopyText(val, label);
    setCopiedKey(key);
    window.setTimeout(() => setCopiedKey(null), 1500);
  };

  const handleVerify = async () => {
    setVerifying(true);
    try {
      const res = await tauriApi.verifyGameFiles(gameId);
      onToast(res.summary, res.status === "mismatch" ? "info" : "success");
      if (res.updatedDb) {
        const refreshed = await tauriApi.getGameDetail(gameId);
        setDetail(refreshed);
        onGameUpdated?.();
      }
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    } finally {
      setVerifying(false);
    }
  };

  const handleFetchCover = async () => {
    setFetchingCover(true);
    try {
      const path = await tauriApi.fetchGameBoxart(gameId);
      setCoverBroken(false);
      if (path) {
        onToast("Boxart cached.", "success");
        const refreshed = await tauriApi.getGameDetail(gameId);
        setDetail(refreshed);
        onGameUpdated?.();
      } else {
        onToast("No boxart found on Libretro-Thumbnails for this title.", "info");
      }
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    } finally {
      setFetchingCover(false);
    }
  };

  const handleFetchMeta = async () => {
    setFetchingMeta(true);
    try {
      const meta = await tauriApi.fetchGameMetadata(gameId);
      if (meta) {
        onToast(`Metadata updated (${meta.provider ?? "scraped"}).`, "success");
        const refreshed = await tauriApi.getGameDetail(gameId);
        setDetail(refreshed);
        onGameUpdated?.();
      } else {
        onToast(
          "No screenshots or metadata found. Configure ScreenScraper or IGDB in Settings -> Integrations for full metadata.",
          "info"
        );
      }
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    } finally {
      setFetchingMeta(false);
    }
  };

  const handleToggleFav = async () => {
    if (!detail) return;
    const next = !(detail.game.isFavorite ?? false);
    try {
      await tauriApi.setGameFavorite(gameId, next);
      setDetail((prev) => (prev ? { ...prev, game: { ...prev.game, isFavorite: next } } : prev));
      onGameUpdated?.();
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    }
  };

  const handlePlayStatusChange = async (value: string) => {
    const next = value === "none" ? null : value;
    try {
      const saved = await tauriApi.setGamePlayStatus(gameId, next);
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              game: {
                ...prev.game,
                playStatus: (saved as GameDetailView["game"]["playStatus"]) ?? null,
              },
            }
          : prev
      );
      onGameUpdated?.();
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    }
  };

  const handleToggleCollection = async (colId: number) => {
    if (!detail) return;
    const current = detail.collectionIds ?? [];
    const has = current.includes(colId);
    try {
      if (has) {
        await tauriApi.removeGamesFromCollection(colId, [gameId]);
      } else {
        await tauriApi.addGamesToCollection(colId, [gameId]);
      }
      setDetail((prev) =>
        prev
          ? {
              ...prev,
              collectionIds: has ? current.filter((id) => id !== colId) : [...current, colId],
            }
          : prev
      );
      onGameUpdated?.();
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    }
  };

  const handleLaunchEmulator = async (profileId?: number) => {
    try {
      const res = await tauriApi.launchGameEmulator(gameId, profileId);
      onToast(`Launched via ${res.launcherName}`, "success");
    } catch (e) {
      onToast(parseAppError(e).message, "error");
    }
  };

  if (error) {
    return <div className="p-6 text-xs text-rose-500">{error}</div>;
  }
  if (!detail) {
    return <div className="p-6 text-xs text-ink-muted">Loading game details...</div>;
  }

  const { game, roms, clones } = detail;
  const visual = getSystemVisual(system.name, system.catalogId);
  const hasMatched = roms.some((r) => Boolean(r.matchedFilePath));
  const statusForBadge: "have" | "missing" | "bad_hash" =
    game.status === "have" ? "have" : game.status === "bad_hash" ? "bad_hash" : "missing";

  const romDiagnoses = roms.map((rom) => describeRomMismatch(rom));
  const hasHashMismatch = romDiagnoses.some((d) => d && d.severity !== "unverified");
  const hasUnverified = romDiagnoses.some((d) => d && d.severity === "unverified");
  const hasVerificationIssue = hasHashMismatch || hasUnverified;

  const effectiveTab: InspectorTab =
    activeTab === "versions" && clones.length === 0 ? "overview" : activeTab;

  return (
    <div className="flex flex-col h-full">
      {/* Pinned Hero Banner & Play Bar */}
      <div
        className="p-5 border-b border-border-subtle space-y-4 shrink-0"
        style={{
          background: `radial-gradient(circle at 0% 0%, ${visual.accentHex}24, transparent 65%), var(--color-surface-elevated)`,
        }}
      >
        <div className="flex gap-4">
          <div
            className="w-24 aspect-[3/4] rounded-xl border border-border-subtle shrink-0 flex flex-col items-center justify-center p-2.5 text-center relative overflow-hidden shadow-lg"
            style={{
              background: `radial-gradient(circle at 50% 35%, ${visual.accentHex}28, transparent 72%), var(--color-surface-card)`,
            }}
          >
            <div
              className="absolute top-0 left-0 right-0 h-1"
              style={{ backgroundColor: visual.accentHex }}
            />
            {game.boxartPath && !coverBroken ? (
              <img
                src={toAssetUrl(game.boxartPath)}
                alt={game.name}
                onError={() => setCoverBroken(true)}
                className="absolute inset-0 w-full h-full object-cover"
              />
            ) : (
              <>
                <ConsoleIcon
                  systemName={system.name}
                  catalogId={system.catalogId}
                  className="w-10 h-10"
                />
                <span className="mt-1.5 text-[9px] font-bold tracking-wider uppercase text-ink-muted">
                  {visual.code}
                </span>
              </>
            )}
          </div>

          <div className="min-w-0 flex-1 space-y-2">
            <div className="flex flex-wrap items-center gap-1.5">
              <StatusBadge
                status={statusForBadge}
                mismatchReason={game.primaryMismatchReason}
                matchMethod={game.primaryMatchMethod}
              />
              {game.status === "partial" && (
                <span className="px-2 py-0.5 rounded-full bg-sky-500/15 border border-sky-500/30 text-sky-400 text-[10px] font-semibold">
                  Partial ({game.matchedRomCount}/{game.romCount})
                </span>
              )}
              {game.classification !== "retail" && (
                <ClassificationBadge type={game.classification} />
              )}
              {game.primaryFormat && (
                <span className="px-1.5 py-0.5 rounded bg-surface-hover border border-border-subtle text-[10px] font-mono uppercase text-ink-secondary">
                  {game.primaryFormat}
                </span>
              )}
            </div>
            <h4 className="text-base font-semibold text-ink-primary leading-snug">{game.name}</h4>
            <div className="flex flex-wrap gap-x-3 gap-y-1 text-[11px] text-ink-secondary">
              <span>{game.region}</span>
              {game.languages && <span>{game.languages}</span>}
              <span className="tabular-nums">{formatBytes(game.totalSize)}</span>
              {game.matchedSize > 0 && (
                <span className="tabular-nums text-ink-muted">
                  {formatBytes(game.matchedSize)} on disk
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Unified Action Row */}
        <div className="flex flex-wrap items-center gap-2">
          {hasMatched && (
            <button
              type="button"
              onClick={() => void handleLaunchEmulator()}
              className="px-4 py-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer shadow-sm"
            >
              <Play className="w-3.5 h-3.5 fill-current" />
              Play
            </button>
          )}
          <button
            type="button"
            onClick={() => void handleToggleFav()}
            className={`px-2.5 py-1.5 rounded-xl border text-xs font-medium flex items-center gap-1.5 cursor-pointer ${
              game.isFavorite
                ? "bg-rose-500/15 border-rose-500/35 text-rose-400"
                : "bg-surface-card border-border-subtle text-ink-secondary hover:text-ink-primary"
            }`}
          >
            <Heart className={`w-3.5 h-3.5 ${game.isFavorite ? "fill-current" : ""}`} />
            {game.isFavorite ? "Favorited" : "Favorite"}
          </button>
          <select
            value={game.playStatus ?? "none"}
            onChange={(e) => void handlePlayStatusChange(e.target.value)}
            className="px-2.5 py-1.5 rounded-xl bg-surface-card border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
          >
            <option value="none">No Status</option>
            <option value="playing">Playing</option>
            <option value="play_next">Play Next</option>
            <option value="completed">Completed</option>
            <option value="backlog">Backlog</option>
          </select>
          {(game.playTimeSecs ?? 0) > 0 && (
            <span className="ml-auto inline-flex items-center gap-1 text-[11px] text-ink-muted tabular-nums">
              <Clock className="w-3 h-3" />
              {formatDuration(game.playTimeSecs)} · {game.playCount ?? 0} play
              {(game.playCount ?? 0) === 1 ? "" : "s"}
            </span>
          )}
        </div>

        {(detail.emulatorProfiles ?? []).length > 1 && hasMatched && (
          <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
            <span className="text-ink-muted">Launch with:</span>
            {(detail.emulatorProfiles ?? []).map((p) => (
              <button
                key={p.id}
                type="button"
                onClick={() => void handleLaunchEmulator(p.id)}
                className="px-2 py-0.5 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-ink-secondary hover:text-ink-primary cursor-pointer"
              >
                {p.name}
              </button>
            ))}
          </div>
        )}
      </div>

      {/* 3-Tab Bar */}
      <div className="px-5 border-b border-border-subtle bg-surface-elevated/60 flex items-center gap-5 text-xs shrink-0">
        <button
          type="button"
          onClick={() => setActiveTab("overview")}
          className={`py-2.5 border-b-2 font-medium transition-colors cursor-pointer ${
            effectiveTab === "overview"
              ? "border-indigo-500 text-ink-primary"
              : "border-transparent text-ink-muted hover:text-ink-primary"
          }`}
        >
          Overview
        </button>

        <button
          type="button"
          onClick={() => setActiveTab("files")}
          className={`py-2.5 border-b-2 font-medium flex items-center gap-1.5 transition-colors cursor-pointer ${
            effectiveTab === "files"
              ? "border-indigo-500 text-ink-primary"
              : "border-transparent text-ink-muted hover:text-ink-primary"
          }`}
        >
          <span>Files &amp; Hashes</span>
          <span className="text-[10px] tabular-nums text-ink-muted">({roms.length})</span>
          {hasVerificationIssue && (
            <span
              className={`w-1.5 h-1.5 rounded-full ${
                hasHashMismatch ? "bg-rose-500" : "bg-indigo-400"
              }`}
              title={hasHashMismatch ? "Hash mismatch detected" : "Unverified file"}
            />
          )}
        </button>

        {clones.length > 0 && (
          <button
            type="button"
            onClick={() => setActiveTab("versions")}
            className={`py-2.5 border-b-2 font-medium flex items-center gap-1.5 transition-colors cursor-pointer ${
              effectiveTab === "versions"
                ? "border-indigo-500 text-ink-primary"
                : "border-transparent text-ink-muted hover:text-ink-primary"
            }`}
          >
            <span>Versions</span>
            <span className="text-[10px] tabular-nums text-ink-muted">({clones.length + 1})</span>
          </button>
        )}
      </div>

      {/* Scrollable Tab Content */}
      <div className="flex-1 overflow-y-auto p-5 space-y-4">
        {effectiveTab === "overview" && (
          <>
            {hasVerificationIssue && (
              <button
                type="button"
                onClick={() => setActiveTab("files")}
                className={`w-full px-3.5 py-2.5 rounded-xl border text-left text-xs flex items-center justify-between gap-2 transition-colors cursor-pointer ${
                  hasHashMismatch
                    ? "bg-rose-500/10 border-rose-500/30 text-rose-400 hover:bg-rose-500/15"
                    : "bg-indigo-500/10 border-indigo-500/30 text-indigo-400 hover:bg-indigo-500/15"
                }`}
              >
                <span className="flex items-center gap-2 font-medium">
                  {hasHashMismatch ? (
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                  ) : (
                    <HelpCircle className="w-3.5 h-3.5 shrink-0" />
                  )}
                  {hasHashMismatch
                    ? "Verification issue detected — inspect in Files & Hashes"
                    : "File format cannot be hashed — inspect in Files & Hashes"}
                </span>
                <span className="text-[11px] shrink-0">→</span>
              </button>
            )}

            {collections.length > 0 && (
              <section className="rounded-xl border border-border-subtle bg-surface-card p-3.5 space-y-2">
                <h5 className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted">
                  Playlists
                </h5>
                <div className="flex flex-wrap items-center gap-1.5">
                  {collections.map((c) => {
                    const member = (detail.collectionIds ?? []).includes(c.id);
                    return (
                      <button
                        key={c.id}
                        type="button"
                        onClick={() => void handleToggleCollection(c.id)}
                        className={`px-2.5 py-1 rounded-full border text-[11px] font-medium cursor-pointer transition-colors ${
                          member
                            ? "bg-indigo-500/15 border-indigo-500/40 text-indigo-400"
                            : "bg-surface-elevated border-border-subtle text-ink-muted hover:text-ink-primary"
                        }`}
                      >
                        {member ? "✓ " : "+ "}
                        {c.name}
                      </button>
                    );
                  })}
                </div>
              </section>
            )}

            {/* Native PC Ports */}
            <section className="rounded-xl border border-border-subtle bg-surface-card p-3.5 space-y-2.5">
              <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-primary">
                <Cpu className="w-3.5 h-3.5 text-indigo-400" />
                Native PC Ports ({(detail.nativePorts ?? []).length})
              </div>
              {(detail.nativePorts ?? []).length === 0 ? (
                <p className="text-[11px] text-ink-muted">
                  No native ports matched — run Sync Native Ports in Settings -&gt; Integrations.
                </p>
              ) : (
                <div className="space-y-2">
                  {(detail.nativePorts ?? []).map((port) => {
                    const statusLabel =
                      port.status === "installed_ready"
                        ? "Installed & Ready"
                        : port.status === "rom_verified_ready"
                          ? "ROM Verified Ready"
                          : port.status === "wrong_revision"
                            ? "Wrong Revision"
                            : "ROM Missing";
                    const statusTone =
                      port.status === "installed_ready"
                        ? "bg-emerald-500/15 text-emerald-500 border-emerald-500/30"
                        : port.status === "rom_verified_ready"
                          ? "bg-indigo-500/15 text-indigo-400 border-indigo-500/30"
                          : port.status === "wrong_revision"
                            ? "bg-amber-500/15 text-amber-500 border-amber-500/30"
                            : "bg-surface-hover text-ink-muted border-border-subtle";
                    return (
                      <div
                        key={port.portId}
                        className="rounded-lg border border-border-subtle bg-surface-elevated p-3 space-y-2 text-[11px]"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex items-center gap-1.5 min-w-0">
                            <span className="font-semibold text-ink-primary truncate">
                              {port.projectName}
                            </span>
                            <span className="px-1.5 py-0.25 rounded bg-surface-hover text-[9px] uppercase text-ink-muted">
                              {port.kind.replace(/_/g, " ")}
                            </span>
                          </div>
                          <span
                            className={`px-2 py-0.5 rounded-full text-[10px] font-semibold border ${statusTone}`}
                          >
                            {statusLabel}
                          </span>
                        </div>

                        {port.hashes.length > 0 && (
                          <div className="text-[10px] text-ink-muted font-mono space-y-0.5">
                            {port.hashes.map((h, idx) => (
                              <div key={idx}>
                                {h.requirementLabel ? `${h.requirementLabel}: ` : ""}
                                {h.sha1 ? `SHA1 ${h.sha1.slice(0, 12)}… ` : ""}
                                {h.discSerial ? `Serial ${h.discSerial} ` : ""}
                                {h.n64Id ? `ID ${h.n64Id}` : ""}
                              </div>
                            ))}
                          </div>
                        )}

                        <div className="flex flex-wrap items-center gap-2 pt-0.5">
                          {game.primaryMatchedPath && (
                            <button
                              type="button"
                              onClick={() =>
                                handleCopy(
                                  `port-rom-${port.portId}`,
                                  game.primaryMatchedPath!,
                                  "verified ROM path"
                                )
                              }
                              className="px-2 py-1 rounded bg-surface-card hover:bg-surface-hover border border-border-subtle text-ink-secondary hover:text-ink-primary inline-flex items-center gap-1 cursor-pointer"
                            >
                              <Copy className="w-3 h-3" />
                              Copy Verified ROM Path
                            </button>
                          )}
                          {(port.customExePath || port.localLaunchPath || port.installedVia) && (
                            <button
                              type="button"
                              onClick={() =>
                                void tauriApi
                                  .launchGameNativePort(game.id, port.portId)
                                  .then((res) => onToast(`Launched ${res.launcherName}`, "success"))
                                  .catch((e) => onToast(parseAppError(e).message, "error"))
                              }
                              className="px-2 py-1 rounded bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/30 text-emerald-500 font-medium inline-flex items-center gap-1 cursor-pointer"
                            >
                              <Play className="w-3 h-3 fill-current" />
                              Play Port
                            </button>
                          )}
                          {port.portKey && (
                            <button
                              type="button"
                              onClick={() => {
                                void pickExecutable(
                                  `Select Executable for ${port.projectName}`
                                ).then((exe) => {
                                  if (!exe || !port.portKey) return;
                                  void tauriApi
                                    .setNativePortLaunchOverride(port.portKey, exe, null)
                                    .then(() => tauriApi.getGameDetail(gameId))
                                    .then((refreshed) => {
                                      setDetail(refreshed);
                                      onToast("Linked local port executable.", "success");
                                    })
                                    .catch((e) => onToast(parseAppError(e).message, "error"));
                                });
                              }}
                              className="px-2 py-1 rounded bg-surface-card hover:bg-surface-hover border border-border-subtle text-ink-secondary hover:text-ink-primary inline-flex items-center gap-1 cursor-pointer"
                            >
                              <FolderOpen className="w-3 h-3" />
                              {port.customExePath ? "Change Exe" : "Link Executable"}
                            </button>
                          )}
                          {port.homepageUrl && (
                            <button
                              type="button"
                              onClick={() => void tauriApi.openExternalUrl(port.homepageUrl!)}
                              className="text-indigo-400 hover:text-indigo-300 inline-flex items-center gap-1 cursor-pointer"
                            >
                              Project Page
                              <ExternalLink className="w-3 h-3" />
                            </button>
                          )}
                          {port.sourceProviders.length > 0 && (
                            <span className="ml-auto text-[10px] text-ink-muted">
                              via{" "}
                              {port.sourceProviders
                                .map((p) => {
                                  switch (p) {
                                    case "awesome_decomp_games":
                                      return "Awesome Decomp Games";
                                    case "decompbuddy":
                                      return "DecompBuddy";
                                    case "fallback_catalog":
                                      return "Verified Catalog";
                                    case "recomplauncher":
                                      return "RecompLauncher";
                                    case "quiver":
                                      return "Quiver";
                                    default:
                                      return p;
                                  }
                                })
                                .join(", ")}
                            </span>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {/* RetroAchievements */}
            <section className="rounded-xl border border-border-subtle bg-surface-card p-3.5 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 text-xs font-semibold text-ink-primary">
                  <Trophy className="w-3.5 h-3.5 text-amber-500" />
                  RetroAchievements
                </div>
                {game.raGameId && (
                  <button
                    type="button"
                    onClick={() =>
                      void tauriApi.openExternalUrl(
                        `https://retroachievements.org/game/${game.raGameId}`
                      )
                    }
                    className="text-[11px] text-indigo-400 hover:text-indigo-300 inline-flex items-center gap-1 cursor-pointer"
                  >
                    View on RA
                    <ExternalLink className="w-3 h-3" />
                  </button>
                )}
              </div>
              {game.raGameId ? (
                game.raStatus === "wrong_revision" ? (
                  <div className="text-[11px] text-amber-500 bg-amber-500/10 border border-amber-500/25 rounded-lg px-2.5 py-2 space-y-1">
                    <p className="font-medium">
                      Has verified ROM — wrong revision for RetroAchievements (
                      {game.raAchievementCount ?? 0} achievements).
                    </p>
                    {clones.some((c) => c.raStatus === "supported") && (
                      <p className="text-ink-secondary">
                        Supported sibling:{" "}
                        {clones
                          .filter((c) => c.raStatus === "supported")
                          .map((c) => (
                            <button
                              key={c.id}
                              type="button"
                              onClick={() => onSelectGame(c.id)}
                              className="underline text-amber-400 hover:text-ink-primary cursor-pointer mr-2"
                            >
                              {c.name}
                            </button>
                          ))}
                      </p>
                    )}
                  </div>
                ) : (
                  <p className="text-[11px] text-emerald-500 font-medium">
                    Supported · {game.raAchievementCount ?? 0} achievements verified by MD5 hash
                  </p>
                )
              ) : (
                <p className="text-[11px] text-ink-muted">
                  Not synced yet — configure your API key and sync in Settings -&gt; Integrations.
                </p>
              )}
            </section>

            {/* About & Screenshots */}
            <section className="rounded-xl border border-border-subtle bg-surface-card p-3.5 space-y-3 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h5 className="text-[10px] font-semibold uppercase tracking-wider text-ink-muted flex items-center gap-1.5">
                  <Database className="w-3.5 h-3.5 text-sky-400" />
                  About &amp; Media
                </h5>
                <div className="flex items-center gap-1.5">
                  {!game.boxartPath && (
                    <button
                      type="button"
                      disabled={fetchingCover}
                      onClick={() => void handleFetchCover()}
                      className="px-2 py-1 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-[11px] font-medium text-ink-primary flex items-center gap-1 cursor-pointer disabled:opacity-50"
                    >
                      <Image className="w-3 h-3 text-sky-400" />
                      {fetchingCover ? "Fetching..." : "Fetch Cover"}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={fetchingMeta}
                    onClick={() => void handleFetchMeta()}
                    className="px-2 py-1 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-[11px] font-medium text-ink-primary flex items-center gap-1 cursor-pointer disabled:opacity-50"
                  >
                    <Database className="w-3 h-3 text-sky-400" />
                    {fetchingMeta ? "Fetching..." : "Fetch Metadata"}
                  </button>
                </div>
              </div>

              {detail.metadata ? (
                <>
                  <div className="flex flex-wrap gap-x-3 gap-y-1 text-[11px] text-ink-secondary">
                    {detail.metadata.releaseYear && (
                      <span>Year: {detail.metadata.releaseYear}</span>
                    )}
                    {detail.metadata.rating != null && (
                      <span className="text-amber-500 font-semibold">
                        ★ {detail.metadata.rating.toFixed(1)} / 10
                      </span>
                    )}
                    {detail.metadata.players && <span>Players: {detail.metadata.players}</span>}
                    {detail.metadata.developer && <span>Dev: {detail.metadata.developer}</span>}
                    {detail.metadata.publisher && <span>Pub: {detail.metadata.publisher}</span>}
                  </div>
                  {detail.metadata.genre && (
                    <div className="flex flex-wrap gap-1">
                      {detail.metadata.genre.split(",").map((g) => (
                        <span
                          key={g}
                          className="px-2 py-0.5 rounded-full bg-surface-elevated border border-border-subtle text-[10px] text-ink-secondary"
                        >
                          {g.trim()}
                        </span>
                      ))}
                    </div>
                  )}
                  {detail.metadata.overview && (
                    <p className="text-[11px] text-ink-secondary leading-relaxed">
                      {detail.metadata.overview}
                    </p>
                  )}
                  {detail.metadata.provider === "libretro" &&
                    !detail.metadata.overview &&
                    !detail.metadata.releaseYear && (
                      <p className="text-[11px] text-ink-muted leading-relaxed">
                        Screenshots loaded from Libretro. Add ScreenScraper or IGDB credentials in
                        Settings -&gt; Integrations for release year, genre, rating, and overview.
                      </p>
                    )}
                  {detail.metadata.screenshots.length > 0 && (
                    <div className="grid grid-cols-2 gap-2 pt-1">
                      {detail.metadata.screenshots.map((shot) => (
                        <button
                          key={shot}
                          type="button"
                          onClick={() => setLightboxShot(shot)}
                          className="rounded-lg overflow-hidden border border-border-subtle hover:border-indigo-500/60 aspect-video bg-surface-base cursor-pointer"
                        >
                          <img
                            src={toAssetUrl(shot)}
                            alt="Screenshot"
                            className="w-full h-full object-cover"
                          />
                        </button>
                      ))}
                    </div>
                  )}
                </>
              ) : game.description && game.description !== game.name ? (
                <p className="text-[11px] text-ink-secondary leading-relaxed">{game.description}</p>
              ) : (
                <p className="text-[11px] text-ink-muted">
                  No rich metadata fetched yet. Use Fetch Metadata above to pull screenshots and
                  details.
                </p>
              )}
            </section>
          </>
        )}

        {effectiveTab === "files" && (
          <div className="space-y-4">
            {/* File Operations Bar */}
            {(hasMatched || game.primaryMatchedPath) && (
              <div className="flex flex-wrap gap-2">
                {game.primaryMatchedPath && (
                  <button
                    type="button"
                    onClick={() => onRevealPath(game.primaryMatchedPath!)}
                    className="px-3 py-1.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    <ExternalLink className="w-3.5 h-3.5 text-ink-muted" />
                    Reveal
                  </button>
                )}
                {hasMatched && (
                  <>
                    <button
                      type="button"
                      disabled={verifying}
                      onClick={() => void handleVerify()}
                      className="px-3 py-1.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                    >
                      <ShieldCheck className="w-3.5 h-3.5 text-emerald-500" />
                      {verifying ? "Verifying..." : "Verify"}
                    </button>
                    <button
                      type="button"
                      onClick={() => onConvertGame(game.id)}
                      className="px-3 py-1.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer"
                    >
                      <RefreshCw className="w-3.5 h-3.5 text-indigo-400" />
                      Convert
                    </button>
                    <button
                      type="button"
                      onClick={() => onTrashGame(game.id)}
                      className="px-3 py-1.5 rounded-xl bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/30 text-xs font-medium text-rose-500 flex items-center gap-1.5 cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                      Recycle Bin
                    </button>
                  </>
                )}
              </div>
            )}

            <section className="space-y-2.5">
              <h5 className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted flex items-center gap-1.5">
                <Disc className="w-3.5 h-3.5" />
                ROMs &amp; Tracks ({roms.length})
              </h5>

              <div className="space-y-2.5">
                {roms.map((rom, romIdx) => {
                  const diagnosis = romDiagnoses[romIdx] ?? null;
                  const badgeReason =
                    diagnosis?.severity === "unverified"
                      ? (rom.mismatchReason ?? "unhashed_format")
                      : rom.mismatchReason;
                  const showFilenameDiff =
                    Boolean(diagnosis?.actualFileName) &&
                    diagnosis!.actualFileName!.toLowerCase() !== rom.romName.toLowerCase();
                  const hashRows: Array<{
                    key: string;
                    label: string;
                    expected: string | null | undefined;
                    actual: string | null | undefined;
                  }> = [
                    { key: "crc", label: "CRC32", expected: rom.crc, actual: rom.matchedCrc },
                    { key: "md5", label: "MD5", expected: rom.md5, actual: rom.matchedMd5 },
                    { key: "sha1", label: "SHA1", expected: rom.sha1, actual: rom.matchedSha1 },
                  ].filter((h) => Boolean(h.expected || h.actual));

                  return (
                    <div
                      key={rom.id}
                      className="rounded-xl border border-border-subtle bg-surface-card p-3.5 space-y-2.5 text-xs"
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <p className="font-medium text-ink-primary break-all">{rom.romName}</p>
                          <p className="text-[11px] text-ink-muted tabular-nums mt-0.5">
                            {formatBytes(rom.size)}
                            {rom.serial ? ` · ${rom.serial}` : ""}
                            {rom.verifiedFormat ? ` · ${rom.verifiedFormat.toUpperCase()}` : ""}
                          </p>
                        </div>
                        <StatusBadge
                          status={rom.status}
                          mismatchReason={badgeReason}
                          matchMethod={rom.matchMethod}
                          tooltip={diagnosis?.headline}
                        />
                      </div>

                      {diagnosis ? (
                        <div
                          className={`rounded-lg border p-2.5 space-y-2.5 ${
                            diagnosis.severity === "unverified"
                              ? "border-indigo-500/30 bg-indigo-500/5"
                              : "border-rose-500/30 bg-rose-500/5"
                          }`}
                        >
                          <div className="space-y-1">
                            <div className="flex flex-wrap items-center justify-between gap-1.5">
                              <span
                                className={`inline-flex items-center gap-1.5 text-[11px] font-semibold ${
                                  diagnosis.severity === "unverified"
                                    ? "text-indigo-400"
                                    : "text-rose-400"
                                }`}
                              >
                                {diagnosis.severity === "unverified" ? (
                                  <HelpCircle className="w-3.5 h-3.5 shrink-0" />
                                ) : (
                                  <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                                )}
                                {diagnosis.headline}
                              </span>
                              {diagnosis.matchMethodLabel && (
                                <span className="px-1.5 py-0.5 rounded bg-surface-base/80 border border-border-subtle text-[10px] text-ink-muted">
                                  Matched via: {diagnosis.matchMethodLabel}
                                </span>
                              )}
                            </div>
                            <p className="text-[11px] text-ink-secondary leading-relaxed">
                              {diagnosis.explanation}
                            </p>
                            <p className="text-[11px] text-ink-muted leading-relaxed">
                              {diagnosis.suggestion}
                            </p>
                            {diagnosis.fuzzyWarning && (
                              <p className="text-[10px] text-amber-500 bg-amber-500/10 border border-amber-500/25 rounded px-2 py-1">
                                Loosely matched by title — this file may belong to another revision
                                or region in the Versions tab.
                              </p>
                            )}
                          </div>

                          <div className="pt-2 border-t border-border-subtle/70 space-y-1.5 text-[11px]">
                            {showFilenameDiff && (
                              <div className="grid grid-cols-[64px_1fr] gap-2 items-start">
                                <span className="text-ink-muted">On disk</span>
                                <span className="font-mono text-[10px] text-ink-primary break-all">
                                  {diagnosis.actualFileName}
                                </span>
                              </div>
                            )}

                            <div className="grid grid-cols-[64px_1fr] gap-2 items-center">
                              <span className="text-ink-muted">Size</span>
                              <div className="flex flex-wrap items-center gap-1.5 tabular-nums">
                                <span className="text-ink-secondary">
                                  Expected {formatBytes(rom.size)}
                                </span>
                                <span className="text-ink-muted">·</span>
                                <span className="text-ink-primary">
                                  On disk {formatBytes(rom.matchedFileSize)}
                                </span>
                                {diagnosis.sizeDelta && (
                                  <span
                                    className={`px-1.5 py-0.5 rounded text-[10px] font-medium border ${
                                      diagnosis.sizeDelta.isExact
                                        ? "bg-emerald-500/10 text-emerald-500 border-emerald-500/25"
                                        : "bg-amber-500/10 text-amber-500 border-amber-500/25"
                                    }`}
                                  >
                                    {diagnosis.sizeDelta.label}
                                    {diagnosis.sizeDelta.headerHint
                                      ? ` · ${diagnosis.sizeDelta.headerHint}`
                                      : ""}
                                  </span>
                                )}
                              </div>
                            </div>

                            {hashRows.length > 0 && (
                              <div className="space-y-1.5 pt-1">
                                <div className="grid grid-cols-[52px_1fr_1fr] gap-2 text-[10px] uppercase tracking-wider text-ink-muted">
                                  <span>Hash</span>
                                  <span>Expected (DAT)</span>
                                  <span>On Disk</span>
                                </div>
                                {hashRows.map((h) => {
                                  const expUpper = h.expected?.toUpperCase() ?? null;
                                  const actUpper = h.actual?.toUpperCase() ?? null;
                                  const matches =
                                    Boolean(expUpper && actUpper) && expUpper === actUpper;
                                  return (
                                    <div
                                      key={h.key}
                                      className="grid grid-cols-[52px_1fr_1fr] gap-2 items-center font-mono text-[10px]"
                                    >
                                      <span className="text-ink-muted">{h.label}</span>
                                      <div className="min-w-0">
                                        {expUpper ? (
                                          <HashChip
                                            label={h.label}
                                            value={expUpper}
                                            showLabel={false}
                                            copied={copiedKey === `${h.key}-exp-${rom.id}`}
                                            onCopy={() =>
                                              handleCopy(
                                                `${h.key}-exp-${rom.id}`,
                                                expUpper,
                                                `expected ${h.label}`
                                              )
                                            }
                                          />
                                        ) : (
                                          <span className="text-ink-muted">—</span>
                                        )}
                                      </div>
                                      <div className="min-w-0">
                                        {actUpper ? (
                                          <HashChip
                                            label={h.label}
                                            value={actUpper}
                                            showLabel={false}
                                            tone={
                                              matches ? "match" : expUpper ? "mismatch" : "neutral"
                                            }
                                            copied={copiedKey === `${h.key}-act-${rom.id}`}
                                            onCopy={() =>
                                              handleCopy(
                                                `${h.key}-act-${rom.id}`,
                                                actUpper,
                                                `on-disk ${h.label}`
                                              )
                                            }
                                          />
                                        ) : (
                                          <span className="text-ink-muted italic font-sans">
                                            Not hashed
                                          </span>
                                        )}
                                      </div>
                                    </div>
                                  );
                                })}
                              </div>
                            )}
                          </div>
                        </div>
                      ) : (
                        <div className="flex flex-wrap gap-1.5 font-mono text-[10px]">
                          {rom.crc && (
                            <HashChip
                              label="CRC32"
                              value={rom.crc.toUpperCase()}
                              copied={copiedKey === `crc-${rom.id}`}
                              onCopy={() =>
                                handleCopy(`crc-${rom.id}`, rom.crc!.toUpperCase(), "CRC32")
                              }
                            />
                          )}
                          {rom.md5 && (
                            <HashChip
                              label="MD5"
                              value={rom.md5.toUpperCase()}
                              copied={copiedKey === `md5-${rom.id}`}
                              onCopy={() =>
                                handleCopy(`md5-${rom.id}`, rom.md5!.toUpperCase(), "MD5")
                              }
                            />
                          )}
                          {rom.sha1 && (
                            <HashChip
                              label="SHA1"
                              value={rom.sha1.toUpperCase()}
                              copied={copiedKey === `sha1-${rom.id}`}
                              onCopy={() =>
                                handleCopy(`sha1-${rom.id}`, rom.sha1!.toUpperCase(), "SHA1")
                              }
                            />
                          )}
                        </div>
                      )}

                      {rom.matchedFilePath && (
                        <div className="pt-1.5 border-t border-border-subtle flex items-center justify-between gap-2 text-[11px] text-ink-secondary">
                          <span className="truncate font-mono" title={rom.matchedFilePath}>
                            <HardDrive className="w-3 h-3 inline mr-1.5 text-ink-muted" />
                            {rom.matchedFilePath}
                          </span>
                          <button
                            type="button"
                            onClick={() => onRevealPath(rom.matchedFilePath!)}
                            className="p-1 rounded hover:bg-surface-hover text-ink-muted hover:text-ink-primary cursor-pointer shrink-0"
                            title="Reveal in Explorer"
                          >
                            <ExternalLink className="w-3 h-3" />
                          </button>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </section>
          </div>
        )}

        {effectiveTab === "versions" && clones.length > 0 && (
          <section className="space-y-2.5">
            <h5 className="text-[11px] font-semibold uppercase tracking-wider text-ink-muted">
              Parent / Clone Family ({clones.length + 1})
            </h5>
            <div className="space-y-1.5">
              {clones.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  onClick={() => onSelectGame(c.id)}
                  className="w-full px-3.5 py-2.5 rounded-xl bg-surface-card hover:bg-surface-hover border border-border-subtle flex items-center justify-between gap-2 text-left text-xs transition-colors cursor-pointer"
                >
                  <span className="truncate text-ink-primary font-medium">{c.name}</span>
                  <span className="flex items-center gap-1.5 shrink-0 text-[10px]">
                    <span className="px-1.5 py-0.5 rounded bg-surface-elevated border border-border-subtle text-ink-muted">
                      {c.region}
                    </span>
                    {c.is1g1r && (
                      <span className="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-500 font-semibold">
                        1G1R
                      </span>
                    )}
                  </span>
                </button>
              ))}
            </div>
          </section>
        )}
      </div>

      {lightboxShot && (
        <div
          className="fixed inset-0 z-[70] bg-black/85 flex items-center justify-center p-6"
          onClick={() => setLightboxShot(null)}
        >
          <button
            type="button"
            onClick={() => setLightboxShot(null)}
            className="absolute top-4 right-4 p-2 rounded-full bg-black/60 text-white hover:bg-black/80 cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
          <img
            src={toAssetUrl(lightboxShot)}
            alt="Screenshot preview"
            className="max-w-full max-h-full rounded-xl border border-border-strong shadow-2xl"
          />
        </div>
      )}
    </div>
  );
}

function HashChip({
  label,
  value,
  copied,
  onCopy,
  showLabel = true,
  tone = "neutral",
}: {
  label: string;
  value: string;
  copied: boolean;
  onCopy: () => void;
  showLabel?: boolean;
  tone?: "neutral" | "match" | "mismatch";
}) {
  const toneClass =
    tone === "match"
      ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-500"
      : tone === "mismatch"
        ? "bg-rose-500/10 border-rose-500/30 text-rose-500"
        : "bg-surface-base border-border-subtle hover:border-border-strong text-ink-secondary hover:text-ink-primary";
  return (
    <button
      type="button"
      onClick={onCopy}
      className={`px-2 py-1 rounded-md border inline-flex items-center gap-1.5 cursor-pointer max-w-full ${toneClass}`}
      title={`Copy ${label}: ${value}`}
    >
      {showLabel && <span className="text-ink-muted">{label}</span>}
      <span className="truncate max-w-[140px]">{value}</span>
      {copied ? (
        <Check className="w-3 h-3 text-emerald-500 shrink-0" />
      ) : (
        <Copy className="w-3 h-3 opacity-50 shrink-0" />
      )}
    </button>
  );
}
