import { useEffect, useState } from "react";
import {
  CheckCircle2,
  Cpu,
  Database,
  FolderOpen,
  Image,
  Loader2,
  RefreshCw,
  Search,
  Trash2,
  Trophy,
} from "lucide-react";
import { pickFolder } from "../../api/dialogs";
import { parseAppError, tauriApi } from "../../api/tauri";
import { formatBytes } from "../../domain/formatters";
import type { MediaCacheStats, NativePortSourceView } from "../../types";

interface IntegrationsSectionProps {
  raUsername: string;
  raApiKey: string;
  screenscraperUsername: string;
  screenscraperPassword: string;
  screenscraperDevId: string;
  screenscraperDevPassword: string;
  igdbClientId: string;
  igdbClientSecret: string;
  autoFetchBoxart: boolean;
  onChangeUsername: (value: string) => void;
  onChangeApiKey: (value: string) => void;
  onChangeScreenscraper: (patch: {
    screenscraperUsername?: string;
    screenscraperPassword?: string;
    screenscraperDevId?: string;
    screenscraperDevPassword?: string;
  }) => void;
  onChangeIgdb: (patch: { igdbClientId?: string; igdbClientSecret?: string }) => void;
  onChangeAutoFetchBoxart: (value: boolean) => void;
  onSynced?: () => void;
}

export function IntegrationsSection({
  raUsername,
  raApiKey,
  screenscraperUsername,
  screenscraperPassword,
  screenscraperDevId,
  screenscraperDevPassword,
  igdbClientId,
  igdbClientSecret,
  autoFetchBoxart,
  onChangeUsername,
  onChangeApiKey,
  onChangeScreenscraper,
  onChangeIgdb,
  onChangeAutoFetchBoxart,
  onSynced,
}: IntegrationsSectionProps) {
  const [raStatus, setRaStatus] = useState<string | null>(null);
  const [raOk, setRaOk] = useState<boolean | null>(null);
  const [raBusy, setRaBusy] = useState(false);

  const [ssStatus, setSsStatus] = useState<string | null>(null);
  const [ssBusy, setSsBusy] = useState(false);
  const [igdbStatus, setIgdbStatus] = useState<string | null>(null);
  const [igdbBusy, setIgdbBusy] = useState(false);

  const [mediaStats, setMediaStats] = useState<MediaCacheStats | null>(null);
  const [mediaMessage, setMediaMessage] = useState<string | null>(null);

  const [portSources, setPortSources] = useState<NativePortSourceView[]>([]);
  const [portMessage, setPortMessage] = useState<string | null>(null);
  const [portBusy, setPortBusy] = useState(false);

  useEffect(() => {
    let active = true;
    void Promise.all([tauriApi.getMediaCacheStats(), tauriApi.getNativePortSources()])
      .then(([stats, sources]) => {
        if (!active) return;
        setMediaStats(stats);
        setPortSources(sources);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const handleTestRa = async () => {
    setRaBusy(true);
    setRaStatus(null);
    try {
      const res = await tauriApi.testRaConnection(raUsername, raApiKey);
      setRaOk(res.ok);
      setRaStatus(res.message);
    } catch (e) {
      setRaOk(false);
      setRaStatus(parseAppError(e).message);
    } finally {
      setRaBusy(false);
    }
  };

  const handleSyncRa = async () => {
    setRaBusy(true);
    setRaStatus(null);
    try {
      const res = await tauriApi.syncRetroachievements();
      setRaOk(res.errors.length === 0);
      setRaStatus(
        `Synced ${res.systemsSynced} system(s): ${res.gamesMatched} exact match(es), ${res.wrongRevisionCount} wrong-revision hint(s).`
      );
      onSynced?.();
    } catch (e) {
      setRaOk(false);
      setRaStatus(parseAppError(e).message);
    } finally {
      setRaBusy(false);
    }
  };

  const handleClearMedia = async () => {
    try {
      const freed = await tauriApi.clearMediaCache();
      setMediaMessage(`Cleared boxart cache (${formatBytes(freed)} freed).`);
      const stats = await tauriApi.getMediaCacheStats();
      setMediaStats(stats);
      onSynced?.();
    } catch (e) {
      setMediaMessage(parseAppError(e).message);
    }
  };

  const handleAutodetectPorts = async () => {
    setPortBusy(true);
    setPortMessage(null);
    try {
      const updated = await tauriApi.autodetectNativePortSources();
      setPortSources(updated);
      setPortMessage("Launcher auto-detection complete.");
    } catch (e) {
      setPortMessage(parseAppError(e).message);
    } finally {
      setPortBusy(false);
    }
  };

  const handleSyncPorts = async () => {
    setPortBusy(true);
    setPortMessage(null);
    try {
      const res = await tauriApi.syncNativePorts();
      const baseMsg = `Synced ${res.portsTotal} native port(s) across ${res.sourcesChecked} source(s) — ${res.matchedGames} game(s) matched (${res.romVerifiedReady} ROM-verified ready, ${res.installedReady} installed).`;
      setPortMessage(
        res.warnings.length > 0 ? `${baseMsg} Warnings: ${res.warnings.join(" | ")}` : baseMsg
      );
      onSynced?.();
    } catch (e) {
      setPortMessage(parseAppError(e).message);
    } finally {
      setPortBusy(false);
    }
  };

  const handleUpdateSource = async (
    src: NativePortSourceView,
    patch: { enabled?: boolean; localPath?: string | null }
  ) => {
    try {
      const updated = await tauriApi.saveNativePortSource({
        provider: src.provider,
        enabled: patch.enabled ?? src.enabled,
        localPath: patch.localPath !== undefined ? patch.localPath : src.localPath,
        catalogUrl: src.catalogUrl,
      });
      setPortSources(updated);
    } catch (e) {
      setPortMessage(parseAppError(e).message);
    }
  };

  return (
    <div className="space-y-5">
      {/* RetroAchievements */}
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Trophy className="w-4 h-4 text-amber-500" />
            <h3 className="text-sm font-semibold text-ink-primary">RetroAchievements</h3>
          </div>
          {raOk === true && (
            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-medium bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
              <CheckCircle2 className="w-3 h-3" />
              Connected
            </span>
          )}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="text-xs font-medium text-ink-secondary">Username</label>
            <input
              type="text"
              value={raUsername}
              onChange={(e) => onChangeUsername(e.target.value)}
              placeholder="Your RA username"
              className="w-full px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-ink-secondary">Web API Key</label>
            <input
              type="password"
              value={raApiKey}
              onChange={(e) => onChangeApiKey(e.target.value)}
              placeholder="••••••••••••••••"
              className="w-full px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={raBusy}
            onClick={() => void handleTestRa()}
            className="px-3 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            {raBusy ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <CheckCircle2 className="w-3.5 h-3.5" />
            )}
            Test Connection
          </button>
          <button
            type="button"
            disabled={raBusy}
            onClick={() => void handleSyncRa()}
            className="px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${raBusy ? "animate-spin" : ""}`} />
            Sync All Systems
          </button>
        </div>

        {raStatus && (
          <p className={`text-xs ${raOk === false ? "text-rose-400" : "text-ink-secondary"}`}>
            {raStatus}
          </p>
        )}
      </div>

      {/* Boxart / Media Cache */}
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Image className="w-4 h-4 text-sky-400" />
            <h3 className="text-sm font-semibold text-ink-primary">
              Boxart Cache (Libretro-Thumbnails)
            </h3>
          </div>
          {mediaStats && (
            <span className="text-[11px] text-ink-muted tabular-nums">
              {mediaStats.cachedCount.toLocaleString()} cached ·{" "}
              {mediaStats.missingCount.toLocaleString()} missing ·{" "}
              {formatBytes(mediaStats.diskBytes)}
            </span>
          )}
        </div>

        <label className="flex items-center gap-2.5 text-xs text-ink-secondary cursor-pointer">
          <input
            type="checkbox"
            checked={autoFetchBoxart}
            onChange={(e) => onChangeAutoFetchBoxart(e.target.checked)}
            className="rounded border-border-strong accent-indigo-600"
          />
          Auto-fetch boxart when opening a game in Game Inspector
        </label>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void handleClearMedia()}
            className="px-3 py-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/30 text-xs font-medium text-rose-400 flex items-center gap-1.5 cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear Boxart Cache
          </button>
        </div>

        {mediaMessage && <p className="text-xs text-ink-secondary">{mediaMessage}</p>}
      </div>

      {/* Rich Metadata Scrapers (ScreenScraper & IGDB) */}
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-5">
        <div className="flex items-center gap-2">
          <Database className="w-4 h-4 text-sky-400" />
          <h3 className="text-sm font-semibold text-ink-primary">
            Rich Metadata &amp; Screenshots (ScreenScraper &amp; IGDB)
          </h3>
        </div>
        <p className="text-xs text-ink-secondary leading-relaxed">
          Optional credentials for release year, genre, developer, publisher, overview, rating, and
          screenshots. Without credentials, WhenInRom falls back to Libretro Snap/Title screenshots.
        </p>

        <div className="space-y-3 pt-1">
          <div className="text-xs font-semibold text-ink-primary">ScreenScraper</div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <input
              type="text"
              value={screenscraperUsername}
              onChange={(e) => onChangeScreenscraper({ screenscraperUsername: e.target.value })}
              placeholder="ScreenScraper username"
              className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
            <input
              type="password"
              value={screenscraperPassword}
              onChange={(e) => onChangeScreenscraper({ screenscraperPassword: e.target.value })}
              placeholder="ScreenScraper password"
              className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
            <input
              type="text"
              value={screenscraperDevId}
              onChange={(e) => onChangeScreenscraper({ screenscraperDevId: e.target.value })}
              placeholder="Dev ID (optional)"
              className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
            <input
              type="password"
              value={screenscraperDevPassword}
              onChange={(e) => onChangeScreenscraper({ screenscraperDevPassword: e.target.value })}
              placeholder="Dev password (optional)"
              className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>
          <div className="flex items-center gap-3">
            <button
              type="button"
              disabled={ssBusy}
              onClick={() => {
                setSsBusy(true);
                setSsStatus(null);
                void tauriApi
                  .testMetadataProvider({
                    provider: "screenscraper",
                    username: screenscraperUsername,
                    password: screenscraperPassword,
                    devId: screenscraperDevId,
                    devPassword: screenscraperDevPassword,
                  })
                  .then((res) => setSsStatus(res.message))
                  .catch((e) => setSsStatus(parseAppError(e).message))
                  .finally(() => setSsBusy(false));
              }}
              className="px-3 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary cursor-pointer disabled:opacity-50"
            >
              {ssBusy ? "Testing..." : "Test ScreenScraper"}
            </button>
            {ssStatus && <span className="text-xs text-ink-secondary">{ssStatus}</span>}
          </div>
        </div>

        <div className="space-y-3 pt-3 border-t border-border-subtle">
          <div className="text-xs font-semibold text-ink-primary">IGDB (via Twitch OAuth)</div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <input
              type="text"
              value={igdbClientId}
              onChange={(e) => onChangeIgdb({ igdbClientId: e.target.value })}
              placeholder="Twitch Client ID"
              className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
            <input
              type="password"
              value={igdbClientSecret}
              onChange={(e) => onChangeIgdb({ igdbClientSecret: e.target.value })}
              placeholder="Twitch Client Secret"
              className="px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary focus:outline-none focus:border-indigo-500"
            />
          </div>
          <div className="flex items-center gap-3">
            <button
              type="button"
              disabled={igdbBusy}
              onClick={() => {
                setIgdbBusy(true);
                setIgdbStatus(null);
                void tauriApi
                  .testMetadataProvider({
                    provider: "igdb",
                    clientId: igdbClientId,
                    clientSecret: igdbClientSecret,
                  })
                  .then((res) => setIgdbStatus(res.message))
                  .catch((e) => setIgdbStatus(parseAppError(e).message))
                  .finally(() => setIgdbBusy(false));
              }}
              className="px-3 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary cursor-pointer disabled:opacity-50"
            >
              {igdbBusy ? "Testing..." : "Test IGDB"}
            </button>
            {igdbStatus && <span className="text-xs text-ink-secondary">{igdbStatus}</span>}
          </div>
        </div>
      </div>

      {/* Big Three Native PC Port Connectors */}
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Cpu className="w-4 h-4 text-indigo-400" />
            <h3 className="text-sm font-semibold text-ink-primary">
              Native PC Ports (Decomp / Recomp)
            </h3>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={portBusy}
              onClick={() => void handleAutodetectPorts()}
              className="px-2.5 py-1.5 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <Search className="w-3.5 h-3.5" />
              Auto-Detect Launchers
            </button>
            <button
              type="button"
              disabled={portBusy}
              onClick={() => void handleSyncPorts()}
              className="px-3 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${portBusy ? "animate-spin" : ""}`} />
              Sync Native Ports
            </button>
          </div>
        </div>

        <div className="space-y-2">
          {portSources.map((src) => (
            <div
              key={src.provider}
              className="rounded-xl border border-border-subtle bg-surface-elevated p-3 flex flex-wrap items-center justify-between gap-3 text-xs"
            >
              <label className="flex items-center gap-2.5 min-w-0 cursor-pointer">
                <input
                  type="checkbox"
                  checked={src.enabled}
                  onChange={(e) => void handleUpdateSource(src, { enabled: e.target.checked })}
                  className="rounded border-border-strong accent-indigo-600"
                />
                <div className="min-w-0">
                  <div className="font-medium text-ink-primary">{src.displayName}</div>
                  {src.localPath ? (
                    <div className="text-[11px] font-mono text-ink-muted truncate max-w-xs">
                      {src.localPath}
                    </div>
                  ) : src.detectedPath ? (
                    <div className="text-[11px] text-emerald-400">Detected: {src.detectedPath}</div>
                  ) : (
                    <div className="text-[11px] text-ink-muted">
                      {src.provider === "awesome_decomp_games"
                        ? "Live community registry (awesome-decomp-games)"
                        : src.provider === "decompbuddy"
                          ? "Live DecompBuddy catalog (finds.json) + optional local folder"
                          : src.provider === "fallback_catalog"
                            ? "Offline built-in catalog with verified ROM hashes"
                            : "Optional local launcher folder (direct launcher integration coming later)"}
                    </div>
                  )}
                </div>
              </label>

              {src.provider !== "fallback_catalog" && src.provider !== "awesome_decomp_games" && (
                <button
                  type="button"
                  onClick={() => {
                    void pickFolder(`Select ${src.displayName} Folder`).then((folder) => {
                      if (folder) {
                        void handleUpdateSource(src, { localPath: folder });
                      }
                    });
                  }}
                  className="px-2.5 py-1 rounded-lg bg-surface-card hover:bg-surface-hover border border-border-subtle text-[11px] text-ink-secondary hover:text-ink-primary flex items-center gap-1 cursor-pointer shrink-0"
                >
                  <FolderOpen className="w-3 h-3" />
                  Browse
                </button>
              )}
            </div>
          ))}
        </div>

        {portMessage && <p className="text-xs text-ink-secondary">{portMessage}</p>}
      </div>
    </div>
  );
}
