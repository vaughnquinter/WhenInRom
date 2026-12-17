import os
import shutil
import sqlite3
import traceback
from pathlib import Path

ROMS_ROOT = Path(r"E:\Emulation\roms")
# Point this to the wheninrom.db your app actually uses:
DB_PATH = Path(r"E:\Projects\WhenInRom\data\wheninrom.db")

DRY_RUN = True  # Set to False after reviewing the output
IGNORE_FILES = {"desktop.ini", "thumbs.db", ".ds_store", "systeminfo.txt"}
# If you use ES-DE and want to treat folders with ONLY systeminfo.txt as empty,
# add "systeminfo.txt" to IGNORE_FILES above.


def norm(p: Path) -> str:
    return os.path.normcase(os.path.normpath(str(p.resolve())))


def get_used_folders(db_path: Path) -> set[str]:
    conn = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    try:
        rows = conn.execute(
            "SELECT rom_folder FROM systems WHERE rom_folder IS NOT NULL AND TRIM(rom_folder) != ''"
        ).fetchall()
    finally:
        conn.close()

    used: set[str] = set()
    for (folder,) in rows:
        p = Path(folder)
        used.add(norm(p))
        # Also protect ancestor folders in case a system points to a nested subfolder
        for parent in p.parents:
            used.add(norm(parent))
    return used


def list_real_files(folder: Path) -> list[Path]:
    files = []
    for root, _, filenames in os.walk(folder):
        for name in filenames:
            if name.lower() not in IGNORE_FILES:
                files.append(Path(root) / name)
    return files


def main() -> None:
    used = get_used_folders(DB_PATH)
    to_delete: list[Path] = []
    kept_used: list[Path] = []
    kept_nonempty: list[tuple[Path, list[Path]]] = []

    for entry in sorted(ROMS_ROOT.iterdir()):
        if not entry.is_dir():
            continue
        if norm(entry) in used:
            kept_used.append(entry)
            continue
        files = list_real_files(entry)
        if files:
            kept_nonempty.append((entry, files))
        else:
            to_delete.append(entry)

    print(f"KEPT (used by WhenInRom): {len(kept_used)}")
    print(f"KEPT (unused, but has files): {len(kept_nonempty)}")
    for folder, files in kept_nonempty:
        sample = ", ".join(f.name for f in files[:3])
        more = f" (+{len(files) - 3} more)" if len(files) > 3 else ""
        print(f"  - {folder.name}: {len(files)} file(s) [{sample}{more}]")

    print(f"\n{'WOULD DELETE' if DRY_RUN else 'DELETING'} (unused & empty): {len(to_delete)}")
    for folder in to_delete:
        print(f"  - {folder}")
        if not DRY_RUN:
            shutil.rmtree(folder)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        traceback.print_exc()
    finally:
        try:
            input("\nPress Enter to close...")
        except EOFError:
            pass