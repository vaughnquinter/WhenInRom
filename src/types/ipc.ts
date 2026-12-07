export type AppErrorCode =
  | "DATABASE_ERROR"
  | "IO_ERROR"
  | "ZIP_ERROR"
  | "DAT_PARSE_ERROR"
  | "NOT_FOUND"
  | "INVALID_INPUT"
  | "CANCELLED"
  | "EXTERNAL_TOOL_ERROR"
  | "INTERNAL_ERROR"
  | "UNKNOWN";

export interface AppError {
  code: AppErrorCode;
  message: string;
}

export type ScanPhase =
  | "discovering"
  | "hashing"
  | "matching"
  | "downloading DAT"
  | "parsing DAT"
  | "refreshing DAT"
  | "copying verified";

export interface ScanProgress {
  systemId: number;
  systemName: string;
  phase: ScanPhase;
  current: number;
  total: number;
  currentFile: string;
}

export type IngestPhase = "discovering" | "hashing" | "sorting" | "extracting";

export interface IngestProgress {
  phase: IngestPhase;
  current: number;
  total: number;
  currentFile: string;
  movedCount: number;
  skippedCount: number;
  unmatchedCount: number;
}

export type DragDropEventPayload =
  | { type: "enter"; paths: string[] }
  | { type: "over" }
  | { type: "drop"; paths: string[] }
  | { type: "leave" };

export type UnlistenFn = () => void;
