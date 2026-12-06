import { pickSaveExportPath } from "../api/dialogs";
import { isTauriRuntime, tauriApi } from "../api/tauri";
import type { RomEntryView } from "../types";

export interface MissingExportPayload {
  defaultFileName: string;
  content: string;
}

export function sanitizeExportFilename(name: string): string {
  const sanitized = name.replace(/[^a-z0-9-_]/gi, "_");
  return sanitized || "system";
}

export function buildSystemMissingExport(
  systemName: string,
  roms: RomEntryView[]
): MissingExportPayload {
  const lines = roms.map(
    (r) => `${r.gameName}\t${r.romName}\t${r.crc ?? ""}\t${r.sha1 ?? ""}`
  );
  return {
    defaultFileName: `${sanitizeExportFilename(systemName)}_missing.txt`,
    content: lines.join("\n"),
  };
}

export function buildAllMissingExport(
  roms: RomEntryView[]
): MissingExportPayload {
  const lines = roms.map(
    (r) =>
      `[${r.systemName}] ${r.gameName} | CRC:${r.crc ?? ""} | SHA1:${r.sha1 ?? ""}`
  );
  return {
    defaultFileName: "wheninrom_missing_list.txt",
    content: lines.join("\n"),
  };
}

export function downloadTextFile(filename: string, content: string): void {
  const blob = new Blob([content], { type: "text/plain" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export async function saveTextExport(
  defaultFileName: string,
  content: string,
  title = "Export Missing ROMs"
): Promise<string | null> {
  if (isTauriRuntime()) {
    const savePath = await pickSaveExportPath(defaultFileName, title);
    if (!savePath) {
      return null;
    }
    await tauriApi.writeExportFile(savePath, content);
    return savePath;
  }

  downloadTextFile(defaultFileName, content);
  return defaultFileName;
}
