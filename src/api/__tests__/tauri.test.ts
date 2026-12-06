import { afterEach, describe, expect, it, vi } from "vitest";
import {
  formatAppError,
  isCancelledError,
  onIngestProgress,
  onScanProgress,
  onStartupSyncComplete,
  parseAppError,
} from "../tauri";

describe("parseAppError", () => {
  it("parses structured Tauri AppError payloads", () => {
    const parsed = parseAppError({
      code: "NOT_FOUND",
      message: "System 42 not found",
    });
    expect(parsed).toEqual({
      code: "NOT_FOUND",
      message: "System 42 not found",
    });
    expect(formatAppError(parsed)).toBe("System 42 not found");
  });

  it("normalizes unknown structured error codes to UNKNOWN while preserving message", () => {
    expect(
      parseAppError({ code: "FUTURE_CODE", message: "Something broke" })
    ).toEqual({
      code: "UNKNOWN",
      message: "Something broke",
    });
  });

  it("parses JSON-serialized structured errors, Error instances, and strings", () => {
    expect(
      parseAppError(
        JSON.stringify({ code: "CANCELLED", message: "Scan cancelled by user." })
      )
    ).toEqual({
      code: "CANCELLED",
      message: "Scan cancelled by user.",
    });

    expect(
      isCancelledError({ code: "CANCELLED", message: "Cancelled." })
    ).toBe(true);
    expect(isCancelledError({ code: "IO_ERROR", message: "Disk full" })).toBe(
      false
    );

    expect(parseAppError(new Error("Boom"))).toEqual({
      code: "UNKNOWN",
      message: "Boom",
    });
    expect(parseAppError("Plain failure")).toEqual({
      code: "UNKNOWN",
      message: "Plain failure",
    });
    expect(parseAppError(null)).toEqual({
      code: "UNKNOWN",
      message: "An unexpected error occurred.",
    });
  });
});

describe("Tauri event subscribers outside Tauri runtime", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    delete (window as unknown as Record<string, unknown>)["__TAURI_INTERNALS__"];
  });

  it("safely no-ops when __TAURI_INTERNALS__ is absent", () => {
    const unlistenScan = onScanProgress(() => {});
    const unlistenIngest = onIngestProgress(() => {});
    const unlistenStartup = onStartupSyncComplete(() => {});

    expect(() => unlistenScan()).not.toThrow();
    expect(() => unlistenIngest()).not.toThrow();
    expect(() => unlistenStartup()).not.toThrow();
  });
});
