import { FolderOpen, FolderPen, FolderPlus, FolderTree, Sparkles } from "lucide-react";
import type { OrganizeOptions } from "../../types";

interface OrganizerSectionProps {
  mainRomFolder: string;
  showEmptyFolders: boolean;
  isScanning: boolean;
  hasMainFolder: boolean;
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
  mainRomFolder,
  showEmptyFolders,
  isScanning,
  hasMainFolder,
  onChangeMainFolder,
  onPickMainFolder,
  onToggleHideEmpty,
  onOrganize,
}: OrganizerSectionProps) {
  return (
    <div className="rounded-xl border border-border-subtle bg-surface-card/70 p-6 space-y-5">
      <div>
        <h3 className="text-sm font-semibold text-zinc-200">ROM Collection Organizer</h3>
        <p className="text-xs text-zinc-400 mt-1">
          Tidy up your Main ROMs folder safely and easily. You&apos;ll always get a preview before
          anything moves—we never overwrite your files, and your database paths update
          automatically.
        </p>
      </div>

      <div className="space-y-1.5">
        <label className="text-xs font-medium text-zinc-400">Main ROMs Folder</label>
        <div className="flex items-center gap-2">
          <input
            type="text"
            value={mainRomFolder}
            onChange={(e) => onChangeMainFolder(e.target.value)}
            placeholder="E:\ROMs"
            className="flex-1 px-3 py-2 rounded-lg bg-zinc-950 border border-zinc-800 text-xs text-zinc-100 focus:outline-none focus:border-indigo-500"
          />
          <button
            type="button"
            onClick={onPickMainFolder}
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
          onChange={(e) => onToggleHideEmpty(e.target.checked)}
          className="mt-0.5 rounded border-zinc-700 bg-zinc-900 text-indigo-600 focus:ring-indigo-500"
        />
        <div className="text-xs">
          <div className="font-medium text-zinc-200">Hide consoles with empty folders</div>
          <div className="text-zinc-500 mt-0.5">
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
            Automatically create folders for any tracked consoles you don&apos;t have set up yet.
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
          className="p-3 rounded-xl bg-zinc-950 hover:bg-zinc-800/80 border border-zinc-800 disabled:opacity-40 text-left space-y-1 transition-colors cursor-pointer"
        >
          <div className="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
            <FolderTree className="w-3.5 h-3.5 text-indigo-400" />
            By Manufacturer
          </div>
          <p className="text-[11px] text-zinc-500">
            Group console folders neatly under their makers (like Nintendo, Sony, and Sega).
          </p>
        </button>
      </div>

      <div className="pt-1 flex items-center justify-between gap-4 border-t border-zinc-800/70">
        <p className="text-[11px] text-zinc-500">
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
  );
}
