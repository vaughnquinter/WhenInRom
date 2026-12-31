import { describe, expect, it } from "vitest";
import { findInboxFolderConflict, normalizePathForCompare, pathsOverlap } from "../paths";

describe("path overlap helpers", () => {
  it("normalizes slashes, trailing separators, whitespace, and case", () => {
    expect(normalizePathForCompare("  E:/Games/ROMs///  ")).toBe("e:\\games\\roms");
  });

  it("allows separate folders and prefix-similar sibling names", () => {
    expect(pathsOverlap("E:\\Downloads\\ROMs", "E:\\ROMs")).toBe(false);
    expect(pathsOverlap("E:\\ROMs_Inbox", "E:\\ROMs")).toBe(false);
    expect(findInboxFolderConflict("E:\\Downloads\\ROMs", "E:\\ROMs", ["E:\\ROMs\\SNES"])).toBe(
      null
    );
    expect(findInboxFolderConflict("E:\\ROMs_Inbox", "E:\\ROMs", ["E:\\ROMs\\SNES"])).toBe(null);
  });

  it("detects exact, nested, and parent overlaps", () => {
    expect(findInboxFolderConflict("e:/games/roms/", "E:\\Games\\ROMs", [])).toBe(
      "E:\\Games\\ROMs"
    );
    expect(findInboxFolderConflict("E:\\Games\\ROMs\\Inbox", "E:\\Games\\ROMs", [])).toBe(
      "E:\\Games\\ROMs"
    );
    expect(
      findInboxFolderConflict("E:\\Games\\ROMs\\SNES\\New", "", ["E:\\Games\\ROMs\\SNES"])
    ).toBe("E:\\Games\\ROMs\\SNES");
    expect(findInboxFolderConflict("E:\\", "E:\\Games\\ROMs", [])).toBe("E:\\Games\\ROMs");
    expect(findInboxFolderConflict("E:\\Games", "E:\\Games\\ROMs", [])).toBe("E:\\Games\\ROMs");
  });

  it("returns null when inbox folder is empty", () => {
    expect(findInboxFolderConflict("   ", "E:\\ROMs", ["E:\\ROMs\\SNES"])).toBe(null);
  });
});
