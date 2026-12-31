import {
  Check,
  ExternalLink,
  FolderOpen,
  FolderPen,
  FolderPlus,
  FolderSearch,
  FolderTree,
  HardDrive,
  RotateCcw,
  Sparkles,
} from "lucide-react";
import type { LibraryMode, OrganizeOptions } from "../../types";

interface OrganizerSectionProps {
  libraryMode: LibraryMode;
  isPortableMode: boolean;
  portableRomsPath: string;
  mainRomFolder: string;
  showEmptyFolders: boolean;
  isScanning: boolean;
  hasMainFolder: boolean;
  onChangeLibraryMode: (mode: LibraryMode) => void;
  onResetToPortableRoms: () => void;
  onOpenExternalFolders: () => void;
  onOpenFolder: (path: string) => void;
  onChangeMainFolder: (value: string) => void;
  onPickMainFolder: () => void;
  onToggleHideEmpty: (hide: boolean) => void;
  onOrganize: (
    options: OrganizeOptions,
    title: string,
    description: string,
    alsoHideEmpty?: boolean
  ) => void;
}

export function OrganizerSection({
  libraryMode,
  isPortableMode,
  portableRomsPath,
  mainRomFolder,
  showEmptyFolders,
  isScanning,
  hasMainFolder,
  onChangeLibraryMode,
  onResetToPortableRoms,
  onOpenExternalFolders,
  onOpenFolder,
  onChangeMainFolder,
  onPickMainFolder,
  onToggleHideEmpty,
  onOrganize,
}: OrganizerSectionProps) {
  const showResetPortable =
    isPortableMode &&
    libraryMode === "managed" &&
    portableRomsPath.trim().length > 0 &&
    mainRomFolder.trim().toLowerCase() !== portableRomsPath.trim().toLowerCase();

  return (
    <div className="space-y-5">
      {/* Library Mode */}
      <div className="rounded-xl border border-border-subtle bg-surface-card p-6 space-y-4">
        <div>
          <h3 className="text-sm font-semibold text-ink-primary">Library Mode</h3>
          <p className="text-xs text-ink-secondary mt-1 leading-relaxed">
            Choose whether WhenInRom manages a single vault root (auto-creating console folders as
            you import games) or tracks your existing folders in place.
          </p>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <button
            type="button"
            onClick={() => onChangeLibraryMode("managed")}
            className={`text-left p-4 rounded-xl border transition-colors space-y-1.5 cursor-pointer ${
              libraryMode === "managed"
                ? "bg-indigo-500/12 border-indigo-500/60"
                : "bg-surface-elevated border-border-subtle hover:border-border-strong"
            }`}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-semibold text-ink-primary flex items-center gap-2">
                <Sparkles className="w-4 h-4 text-indigo-400" />
                Managed Vault
              </span>
              {libraryMode === "managed" && <Check className="w-4 h-4 text-indigo-400 shrink-0" />}
            </div>
            <p className="text-[11px] text-ink-secondary leading-relaxed">
              Automatically links new DATs and creates console folders lazily on first import.
              Portable builds relocate paths automatically if moved.
            </p>
          </button>

          <button
            type="button"
            onClick={() => onChangeLibraryMode("external")}
            className={`text-left p-4 rounded-xl border transition-colors space-y-1.5 cursor-pointer ${
              libraryMode === "external"
                ? "bg-emerald-500/12 border-emerald-500/60"
                : "bg-surface-elevated border-border-subtle hover:border-border-strong"
            }`}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-semibold text-ink-primary flex items-center gap-2">
                <HardDrive className="w-4 h-4 text-emerald-500" />
                External Library (In-Place)
              </span>
              {libraryMode === "external" && (
                <Check className="w-4 h-4 text-emerald-500 shrink-0" />
              )}
            </div>
            <p className="text-[11px] text-ink-secondary leading-relaxed">
              Tracks existing folders for RetroArch, ES-DE, or LaunchBox as-is without moving or
              restructuring files.
            </p>
          </button>
        </div>

        <div className="space-y-1.5 pt-1">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label className="text-xs font-medium text-ink-secondary">
              {libraryMode === "managed" ? "Vault Root Folder" : "Main ROMs Folder"}
            </label>
            {showResetPortable && (
              <button
                type="button"
                onClick={onResetToPortableRoms}
                className="text-[11px] text-indigo-400 hover:text-indigo-300 inline-flex items-center gap-1 cursor-pointer"
              >
                <RotateCcw className="w-3 h-3" />
                Use Portable ROMs
              </button>
            )}
          </div>
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={mainRomFolder}
              onChange={(e) => onChangeMainFolder(e.target.value)}
              placeholder={libraryMode === "managed" ? portableRomsPath || "ROMs" : "E:\\ROMs"}
              className="flex-1 px-3 py-2 rounded-lg bg-surface-base border border-border-subtle text-xs text-ink-primary font-mono focus:outline-none focus:border-indigo-500"
            />
            <button
              type="button"
              onClick={onPickMainFolder}
              className="px-3 py-2 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-xs font-medium text-ink-primary flex items-center gap-1.5 cursor-pointer shrink-0"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Browse
            </button>
            {hasMainFolder && (
              <button
                type="button"
                onClick={() => onOpenFolder(mainRomFolder)}
                title="Open in Explorer"
                className="p-2 rounded-lg bg-surface-elevated hover:bg-surface-hover border border-border-subtle text-ink-secondary hover:text-ink-primary cursor-pointer shrink-0"
              >
                <ExternalLink className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
          {libraryMode === "external" && (
            <div className="pt-2">
              <button
                type="button"
                disabled={isScanning}
                onClick={onOpenExternalFolders}
                className="px-3 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/35 text-xs font-medium text-emerald-500 inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-40"
              >
                <FolderSearch className="w-3.5 h-3.5" />
                Discover Subfolders...
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Organizer Tools */}
      <div className="rounded-xl border border-border-subtle bg-surface-card p-6 space-y-5">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-sm font-semibold text-ink-primary">ROM Collection Organizer</h3>
            <span className="px-2 py-0.5 rounded-full bg-surface-elevated border border-border-subtle text-[10px] font-medium text-ink-secondary">
              Optional · Preview before applying
            </span>
          </div>
          <p className="text-xs text-ink-secondary mt-1.5 leading-relaxed">
            Optional folder restructuring tools. If you already like your existing folder layout
            (for RetroArch, ES-DE, or LaunchBox), you don&apos;t need to use these. Every action
            previews changes first, never overwrites files, and can be undone from the Job Queue.
          </p>
        </div>

        <label className="flex items-start gap-3 p-3 rounded-xl bg-surface-elevated border border-border-subtle cursor-pointer">
          <input
            type="checkbox"
            checked={!showEmptyFolders}
            onChange={(e) => onToggleHideEmpty(e.target.checked)}
            className="mt-0.5 rounded border-border-strong accent-indigo-600"
          />
          <div className="text-xs">
            <div className="font-medium text-ink-primary">Hide consoles with empty folders</div>
            <div className="text-ink-muted mt-0.5">
              Keeps empty system folders out of your sidebar, overall progress, and &quot;What I
              Need&quot; list.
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
                "Pre-creates empty folders inside your ROMs directory for any tracked consoles you don't have on disk yet."
              )
            }
            className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
              <FolderPlus className="w-3.5 h-3.5 text-indigo-400" />
              Create Missing
            </div>
            <p className="text-[11px] text-ink-muted">
              {libraryMode === "managed"
                ? "Pre-create empty folders for all tracked consoles (normally created automatically on import)."
                : "Create folders for any tracked consoles you don't have set up yet."}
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
            className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
              <FolderPen className="w-3.5 h-3.5 text-indigo-400" />
              Rename Folders
            </div>
            <p className="text-[11px] text-ink-muted">
              Standardize your folder names to match the app&apos;s naming format.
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
            className="p-3 rounded-xl bg-surface-elevated hover:bg-surface-hover border border-border-subtle disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-xs font-medium text-ink-primary">
              <FolderTree className="w-3.5 h-3.5 text-indigo-400" />
              By Manufacturer
            </div>
            <p className="text-[11px] text-ink-muted">
              Group console folders neatly under their makers (like Nintendo, Sony, and Sega).
            </p>
          </button>
        </div>

        <div className="pt-3 flex items-center justify-between gap-4 border-t border-border-subtle">
          <p className="text-[11px] text-ink-muted">
            Full cleanup creates any missing folders, groups them by manufacturer, and hides empty
            consoles in one go.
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
    </div>
  );
}
