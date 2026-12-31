import { open, save } from "@tauri-apps/plugin-dialog";
import { isTauriRuntime } from "./tauri";

export async function pickDatFiles(): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const selected = await open({
    multiple: true,
    title: "Select DAT / XML Files (No-Intro, Redump, MAME)",
    filters: [
      {
        name: "DAT Files",
        extensions: ["dat", "xml"],
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickDatPackZip(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    multiple: false,
    title: "Select No-Intro / Redump DAT Pack (.zip)",
    filters: [
      {
        name: "DAT Pack Archive",
        extensions: ["zip"],
      },
    ],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickSingleDatFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    multiple: false,
    title: "Select Replacement DAT / XML File",
    filters: [
      {
        name: "DAT Files",
        extensions: ["dat", "xml"],
      },
    ],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickFolder(title = "Select ROM Folder"): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title,
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickSaveExportPath(
  defaultFileName: string,
  title = "Export Missing ROMs"
): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await save({
    title,
    defaultPath: defaultFileName,
    filters: [
      {
        name: "Text Files",
        extensions: ["txt"],
      },
    ],
  });
  return selected ?? null;
}

export async function pickSaveDiagnosticsPath(
  defaultFileName = "wheninrom-diagnostics.log"
): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await save({
    title: "Export Diagnostics Log",
    defaultPath: defaultFileName,
    filters: [
      {
        name: "Log / Text Files",
        extensions: ["log", "txt"],
      },
    ],
  });
  return selected ?? null;
}

export async function pickExecutable(title = "Select Executable"): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    multiple: false,
    title,
    filters: [
      {
        name: "Executables",
        extensions: ["exe", "app", "AppImage", "sh", "bat", "cmd", "*"],
      },
    ],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickCoreFile(title = "Select Emulator Core"): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    multiple: false,
    title,
    filters: [
      {
        name: "Libretro Cores",
        extensions: ["dll", "so", "dylib"],
      },
    ],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}
