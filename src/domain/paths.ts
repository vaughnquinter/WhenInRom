export function normalizePathForCompare(path: string): string {
  return path.trim().replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
}

export function pathsOverlap(a: string, b: string): boolean {
  const na = normalizePathForCompare(a);
  const nb = normalizePathForCompare(b);
  if (!na || !nb) return false;
  return na === nb || na.startsWith(`${nb}\\`) || nb.startsWith(`${na}\\`);
}

export function findInboxFolderConflict(
  inboxFolder: string,
  mainRomFolder: string,
  linkedFolders: readonly string[]
): string | null {
  if (!inboxFolder.trim()) return null;
  if (mainRomFolder.trim() && pathsOverlap(inboxFolder, mainRomFolder)) {
    return mainRomFolder;
  }
  for (const folder of linkedFolders) {
    if (folder.trim() && pathsOverlap(inboxFolder, folder)) {
      return folder;
    }
  }
  return null;
}
