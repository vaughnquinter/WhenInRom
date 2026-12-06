import { afterEach, describe, expect, it, vi } from "vitest";
import type { RomEntryView } from "../../types";

const { mockInvoke, mockSave } = vi.hoisted(() => ({
  mockInvoke: vi.fn(),
  mockSave: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: mockInvoke,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  save: mockSave,
}));

import {
  buildAllMissingExport,
  buildSystemMissingExport,
  sanitizeExportFilename,
  saveTextExport,
} from "../exporters";

function makeRom(overrides: Partial<RomEntryView> = {}): RomEntryView {
  return {
    id: 1,
    systemId: 1,
    systemName: "Nintendo - SNES",
    gameName: "Super Mario World (USA)",
    romName: "Super Mario World (USA).sfc",
    region: "USA",
    size: 524288,
    crc: "b19ed489",
    md5: null,
    sha1: "6b47bb75d16514b6a476aa03a3a68eb40b973503",
    serial: null,
    status: "missing",
    classification: "retail",
    matchedFilePath: null,
    matchedFileSize: null,
    matchedCrc: null,
    ...overrides,
  };
}

describe("exporters", () => {
  afterEach(() => {
    vi.clearAllMocks();
    delete (window as unknown as Record<string, unknown>)["__TAURI_INTERNALS__"];
  });

  it("sanitizes system names for default filenames", () => {
    expect(sanitizeExportFilename("Nintendo - SNES (Redump)")).toBe(
      "Nintendo_-_SNES__Redump_"
    );
    expect(sanitizeExportFilename("")).toBe("system");
  });

  it("builds tab-separated system missing export payload", () => {
    const payload = buildSystemMissingExport("Nintendo - SNES", [makeRom()]);
    expect(payload.defaultFileName).toBe("Nintendo_-_SNES_missing.txt");
    expect(payload.content).toBe(
      "Super Mario World (USA)\tSuper Mario World (USA).sfc\tb19ed489\t6b47bb75d16514b6a476aa03a3a68eb40b973503"
    );
  });

  it("builds multi-system missing export payload", () => {
    const payload = buildAllMissingExport([
      makeRom({ crc: null, sha1: null }),
    ]);
    expect(payload.defaultFileName).toBe("wheninrom_missing_list.txt");
    expect(payload.content).toBe(
      "[Nintendo - SNES] Super Mario World (USA) | CRC: | SHA1:"
    );
  });

  it("uses native save dialog and write_export_file inside Tauri runtime", async () => {
    (window as unknown as Record<string, unknown>)["__TAURI_INTERNALS__"] = {};
    mockSave.mockResolvedValue("C:\\Exports\\missing.txt");
    mockInvoke.mockResolvedValue(undefined);

    const saved = await saveTextExport("missing.txt", "line1\nline2", "Export");
    expect(saved).toBe("C:\\Exports\\missing.txt");
    expect(mockSave).toHaveBeenCalledWith({
      title: "Export",
      defaultPath: "missing.txt",
      filters: [{ name: "Text Files", extensions: ["txt"] }],
    });
    expect(mockInvoke).toHaveBeenCalledWith("write_export_file", {
      path: "C:\\Exports\\missing.txt",
      content: "line1\nline2",
    });
  });

  it("returns null without invoking write_export_file when save dialog is cancelled", async () => {
    (window as unknown as Record<string, unknown>)["__TAURI_INTERNALS__"] = {};
    mockSave.mockResolvedValue(null);

    const saved = await saveTextExport("missing.txt", "line1");
    expect(saved).toBeNull();
    expect(mockInvoke).not.toHaveBeenCalled();
  });
});
