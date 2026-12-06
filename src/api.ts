import {
  pickDatFiles,
  pickDatPackZip,
  pickFolder,
  pickSaveExportPath,
  pickSingleDatFile,
} from "./api/dialogs";
import { tauriApi } from "./api/tauri";

export const api = {
  ...tauriApi,
  pickDatFiles,
  pickDatPackZip,
  pickSingleDatFile,
  pickFolder,
  pickSaveExportPath,
};

export * from "./api/index";
export {
  formatBytes,
  formatEpoch,
  formatPercent,
  formatTailPath,
  getPercentColorClass,
} from "./domain/formatters";
