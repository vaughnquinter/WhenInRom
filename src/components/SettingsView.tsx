import { useEffect, useState } from "react";
import {
  Save,
  Check,
  FolderPlus,
  FolderPen,
  FolderTree,
  Sparkles,
  FolderOpen,
  Download,
  Plus,
  PackageOpen,
  RefreshCw,
} from "lucide-react";
import { api } from "../api";
import type { AppSettings, OrganizeOptions } from "../types";

interface SettingsViewProps {
  showEmptyFolders: boolean;
  oneG1rEnabled: boolean;
  isScanning: boolean;
  onToggleShowEmpty: (nextShowEmpty: boolean) => void;
  onToggleOneG1r: (nextEnabled: boolean) => void;
  onSettingsSaved: () => void;
  onOrganize: (
    options: OrganizeOptions,
    title: string,
    description: string,
    alsoHideEmpty?: boolean
  ) => void;
  onOpenPreload: () => void;
  onImportDats: () => void;
  onImportDatPackZip: () => void;
  onImportDatPackFolder: () => void;
  onRefreshAllDats: () => void;
}

export function SettingsView({
  showEmptyFolders,
  oneG1rEnabled,
  isScanning,
  onToggleShowEmpty,
  onToggleOneG1r,
  onSettingsSaved,
  onOrganize,
  onOpenPreload,
  onImportDats,
  onImportDatPackZip,
  onImportDatPackFolder,
  onRefreshAllDats,
}: SettingsViewProps) {
  const [settings, setSettings] = useState<AppSettings>({
    sevenZipPath: "",
    chdmanPath: "",
    raUsername: "",
    raApiKey: "",
    mainRomFolder: "",
    hideEmptyConsoles: false,
    oneG1rEnabled: false,
    oneG1rRegionOrder: "USA,World,Europe,Japan,Other",
  });
  const [saved, setSaved] = useState(false);
  const [activeSection, setActiveSection] = useState<
    "dats" | "organizer" | "general" | "integrations"
  >("dats");

  useEffect(() => {
    api.getSettings().then(setSettings);
  }, [oneG1rEnabled, showEmptyFolders]);

  const handlePickMainFolder = async () => {
    const folder = await api.pickFolder("Select Main ROMs Folder");
    if (!folder) return;
    const updated = { ...settings, mainRomFolder: folder };
    setSettings(updated);
    await api.saveSettings(updated);
  };

  const handleToggleHideEmpty = async (hide: boolean) => {
    const updated = { ...settings, hideEmptyConsoles: hide };
    setSettings(updated);
    onToggleShowEmpty(!hide);
  };

  const handleToggle1G1R = async (enabled: boolean) => {
    const updated = { ...settings, oneG1rEnabled: enabled };
    setSettings(updated);
    onToggleOneG1r(enabled);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.saveSettings({
      ...settings,
      hideEmptyConsoles: !showEmptyFolders,
      oneG1rEnabled,
    });
    onSettingsSaved();
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  const hasMainFolder = settings.mainRomFolder.trim().length > 0;

  return (
    <div className="p-6 lg:p-8 max-w-3xl mx-auto space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold tracking-tight text-zinc-100">
            Settings & Tools
          </h2>
          <p className="text-xs text-zinc-400 mt-1">
            Manage DATs, organize folders, configure 1G1R &amp; archive helpers
          </p>
        </div>

        <div className="flex items-center rounded-xl bg-surface-elevated border border-border-subtle p-1 text-xs">
          {(
            [
              { id: "dats", label: "DATs" },
              { id: "organizer", label: "Organizer" },
              { id: "general", label: "1G1R & Paths" },
              { id: "integrations", label: "Integrations" },
            ] as const
          ).map((tab) => (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveSection(tab.id)}
              className={`px-3 py-1.5 rounded-lg font-medium transition-colors cursor-pointer ${
                activeSection === tab.id
                  ? "bg-zinc-800 text-zinc-100"
                  : "text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>
      </div>

      {activeSection === "dats" && (
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
        <div>
          <h3 className="text-sm font-semibold text-zinc-200">
            DAT Setup &amp; Management
          </h3>
          <p className="text-xs text-zinc-400 mt-1">
            Preloaded DATs come from <span className="text-zinc-300">libretro-database</span>,
            which is convenient for quick setup but can lag behind official
            No-Intro and Redump releases. For the latest preservation sets,
            import a DAT pack or local <code className="text-zinc-300">.dat</code> /{" "}
            <code className="text-zinc-300">.xml</code> files below.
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
            <p className="text-[11px] text-zinc-500">
              Load individual .dat or .xml files from disk.
            </p>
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
            <p className="text-[11px] text-zinc-500">
              Import all .dat and .xml files from a folder.
            </p>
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
              Re-download fresh DATs from libretro-database for all catalog
              systems and re-scan.
            </p>
          </button>
        </div>
      </div>
      )}

      {activeSection === "organizer" && (
      <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-5">
        <div>
          <h3 className="text-sm font-semibold text-zinc-200">
            ROM Collection Organizer
          </h3>
          <p className="text-xs text-zinc-400 mt-1">
            Tidy up your Main ROMs folder safely and easily. You&apos;ll always
            get a preview before anything moves—we never overwrite your files,
            and your database paths update automatically.
          </p>
        </div>

        <div className="space-y-1.5">
          <label className="text-xs font-medium text-zinc-400">
            Main ROMs Folder
          </label>
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={settings.mainRomFolder}
              onChange={(e) =>
                setSettings({ ...settings, mainRomFolder: e.target.value })
              }
              placeholder="E:\ROMs"
              className="flex-1 px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
            />
            <button
              type="button"
              onClick={handlePickMainFolder}
              className="px-3 py-2 rounded-lg bg-zinc-800 hover:bg-zinc-700 text-xs font-medium text-zinc-200 flex items-center gap-1.5 cursor-pointer shrink-0"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Browse
            </button>
          </div>
        </div>

        <label className="flex items-start gap-3 p-3 rounded-xl bg-zinc-950/70 border border-zinc-800/80 cursor-pointer">
          <input
            type="checkbox"
            checked={!showEmptyFolders}
            onChange={(e) => handleToggleHideEmpty(e.target.checked)}
            className="mt-0.5 rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
          />
          <div className="text-xs">
            <div className="font-medium text-zinc-200">
              Hide consoles with empty folders
            </div>
            <div className="text-zinc-500 mt-0.5">
              Keeps empty system folders out of your sidebar, overall progress,
              and &quot;What I Need&quot; list.
            </div>
          </div>
        </label>

        <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
          <button
            type="button"
            disabled={!hasMainFolder || isScanning}
            onClick={() =>
              onOrganize(
                {
                  createMissingFolders: true,
                  renameFolders: false,
                  nestByManufacturer: false,
                },
                "Create Missing Console Folders",
                "Automatically creates folders inside your Main ROMs directory for any tracked consoles you don't have set up yet."
              )
            }
            className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
              <FolderPlus className="w-3.5 h-3.5 text-indigo-400" />
              Create Missing
            </div>
            <p className="text-[11px] text-zinc-500">
              Automatically create folders for any tracked consoles you
              don&apos;t have set up yet.
            </p>
          </button>

          <button
            type="button"
            disabled={!hasMainFolder || isScanning}
            onClick={() =>
              onOrganize(
                {
                  createMissingFolders: false,
                  renameFolders: true,
                  nestByManufacturer: false,
                },
                "Rename Console Folders",
                "Standardizes your folder names to match the app's naming format. Note: external emulator playlists pointing to old paths will need updating."
              )
            }
            className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
              <FolderPen className="w-3.5 h-3.5 text-indigo-400" />
              Rename Folders
            </div>
            <p className="text-[11px] text-zinc-500">
              Standardize your folder names to match the app&apos;s naming
              format.
            </p>
          </button>

          <button
            type="button"
            disabled={!hasMainFolder || isScanning}
            onClick={() =>
              onOrganize(
                {
                  createMissingFolders: false,
                  renameFolders: false,
                  nestByManufacturer: true,
                },
                "Organize by Manufacturer",
                "Groups console folders neatly under their makers (like Nintendo, Sony, and Sega) without overwriting existing files. Note: external emulator paths will change."
              )
            }
            className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
              <FolderTree className="w-3.5 h-3.5 text-indigo-400" />
              By Manufacturer
            </div>
            <p className="text-[11px] text-zinc-500">
              Group console folders neatly under their makers (like Nintendo,
              Sony, and Sega).
            </p>
          </button>
        </div>

        <div className="pt-1 flex items-center justify-between gap-4 border-t border-zinc-800/70">
          <p className="text-[11px] text-zinc-500">
            Full cleanup creates any missing folders, groups them by
            manufacturer, and hides empty consoles in one go.
          </p>
          <button
            type="button"
            disabled={!hasMainFolder || isScanning}
            onClick={() =>
              onOrganize(
                {
                  createMissingFolders: true,
                  renameFolders: true,
                  nestByManufacturer: true,
                },
                "Full Collection Cleanup",
                "Creates any missing folders, groups them under Manufacturer/Short Name (e.g. Nintendo/Game Boy), and hides empty consoles. Note: external emulator paths will change.",
                true
              )
            }
            className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-medium flex items-center gap-1.5 shrink-0 transition-colors cursor-pointer"
          >
            <Sparkles className="w-3.5 h-3.5" />
            Run Full Cleanup
          </button>
        </div>
      </div>
      )}

      <form onSubmit={handleSave} className="space-y-6">
        {activeSection === "general" && (
        <>
        <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-zinc-200">
                1G1R Mode (One Game, One ROM)
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                Avoid seeing five versions of the same game in your library.
                This automatically picks your best playable copy using the
                region priority below and the newest revisions, while keeping
                extra regional releases, BIOS files, and prototypes out of your
                completion stats.
              </p>
            </div>
          </div>

          <label className="flex items-center gap-3 p-3 rounded-xl bg-zinc-950/70 border border-zinc-800/80 cursor-pointer">
            <input
              type="checkbox"
              checked={oneG1rEnabled}
              onChange={(e) => handleToggle1G1R(e.target.checked)}
              className="rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
            />
            <span className="text-xs font-medium text-zinc-200">
              Enable 1G1R filtering across Overview, Systems, and What I Need
            </span>
          </label>

          <div className="space-y-2">
            <label className="text-xs font-medium text-zinc-400">
              Region Priority Order (comma-separated, highest priority first)
            </label>
            <input
              type="text"
              value={settings.oneG1rRegionOrder}
              onChange={(e) =>
                setSettings({ ...settings, oneG1rRegionOrder: e.target.value })
              }
              placeholder="USA,World,Europe,Japan,Other"
              className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
            />
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] text-zinc-500 mr-1">Presets:</span>
              {[
                "USA,World,Europe,Japan,Other",
                "Europe,World,USA,Japan,Other",
                "Japan,World,USA,Europe,Other",
              ].map((preset) => (
                <button
                  key={preset}
                  type="button"
                  onClick={() =>
                    setSettings({ ...settings, oneG1rRegionOrder: preset })
                  }
                  className="px-2 py-0.5 rounded bg-zinc-950 hover:bg-zinc-800 border border-zinc-800 text-[10px] text-zinc-400 hover:text-zinc-200 cursor-pointer"
                >
                  {preset}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
          <h3 className="text-sm font-semibold text-zinc-200">
            Archive & Disc Tools
          </h3>
          <div className="space-y-1.5">
            <label className="text-xs font-medium text-zinc-400">
              7-Zip Executable Path (for .7z / .rar scanning)
            </label>
            <input
              type="text"
              value={settings.sevenZipPath}
              onChange={(e) =>
                setSettings({ ...settings, sevenZipPath: e.target.value })
              }
              placeholder="C:\Program Files\7-Zip\7z.exe"
              className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
            />
            <p className="text-[11px] text-zinc-500">
              Reads archive headers directly without extracting files to disk.
            </p>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-zinc-400">
              chdman Executable Path (optional — .chd v4/v5 SHA1 is built-in)
            </label>
            <input
              type="text"
              value={settings.chdmanPath}
              onChange={(e) =>
                setSettings({ ...settings, chdmanPath: e.target.value })
              }
              placeholder="C:\Emulation\tools\chdman.exe"
              className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
            />
          </div>
        </div>
        </>
        )}

        {activeSection === "integrations" && (
        <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-zinc-200">
              RetroAchievements (Upcoming)
            </h3>
            <span className="px-2 py-0.5 rounded-full text-[10px] font-medium bg-indigo-500/15 text-indigo-300 border border-indigo-500/25">
              Ready for API
            </span>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <label className="text-xs font-medium text-zinc-400">
                Username
              </label>
              <input
                type="text"
                value={settings.raUsername}
                onChange={(e) =>
                  setSettings({ ...settings, raUsername: e.target.value })
                }
                placeholder="Your RA username"
                className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium text-zinc-400">
                Web API Key
              </label>
              <input
                type="password"
                value={settings.raApiKey}
                onChange={(e) =>
                  setSettings({ ...settings, raApiKey: e.target.value })
                }
                placeholder="••••••••••••••••"
                className="w-full px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
              />
            </div>
          </div>
        </div>
        )}

        <div className="flex items-center justify-between gap-3 pt-2">
          <button
            type="button"
            onClick={() => api.openDataDir()}
            className="px-3.5 py-2 rounded-xl bg-zinc-900 hover:bg-zinc-800 border border-zinc-800 text-zinc-300 text-xs font-medium flex items-center gap-2 transition-colors cursor-pointer"
            title="Open the portable data folder containing your database, DATs, and window state"
          >
            <FolderOpen className="w-4 h-4 text-zinc-400" />
            Open Data Folder
          </button>

          <button
            type="submit"
            className="px-4 py-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-medium flex items-center gap-2 transition-colors cursor-pointer"
          >
            {saved ? (
              <>
                <Check className="w-4 h-4" />
                Saved
              </>
            ) : (
              <>
                <Save className="w-4 h-4" />
                Save Settings
              </>
            )}
          </button>
        </div>
      </form>
    </div>
  );
}
