import { getCurrentWindow } from "@tauri-apps/api/window";
import type { DragDropEventPayload, UnlistenFn } from "../types";
import { isTauriRuntime } from "./tauri";

export async function showWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await getCurrentWindow().show();
  } catch {
    // Ignore outside Tauri
  }
}

export async function minimizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await getCurrentWindow().minimize();
  } catch {
    // Ignore outside Tauri
  }
}

export async function toggleMaximizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await getCurrentWindow().toggleMaximize();
  } catch {
    // Ignore outside Tauri
  }
}

export async function closeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await getCurrentWindow().close();
  } catch {
    // Ignore outside Tauri
  }
}

export async function isWindowMaximized(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  try {
    return await getCurrentWindow().isMaximized();
  } catch {
    return false;
  }
}

export function onWindowResized(handler: () => void): UnlistenFn {
  if (!isTauriRuntime()) {
    return () => {};
  }

  let disposed = false;
  let unlisten: UnlistenFn | null = null;

  try {
    getCurrentWindow()
      .onResized(() => {
        if (!disposed) {
          handler();
        }
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});
  } catch {
    // Ignore outside Tauri
  }

  return () => {
    disposed = true;
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  };
}

export function onWindowDragDrop(
  handler: (payload: DragDropEventPayload) => void
): UnlistenFn {
  if (!isTauriRuntime()) {
    return () => {};
  }

  let disposed = false;
  let unlisten: UnlistenFn | null = null;

  try {
    getCurrentWindow()
      .onDragDropEvent((event) => {
        if (disposed) return;
        const payload = event.payload;
        if (payload.type === "enter") {
          handler({ type: "enter", paths: payload.paths });
        } else if (payload.type === "over") {
          handler({ type: "over" });
        } else if (payload.type === "drop") {
          handler({ type: "drop", paths: payload.paths });
        } else if (payload.type === "leave") {
          handler({ type: "leave" });
        }
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});
  } catch {
    // Ignore outside Tauri
  }

  return () => {
    disposed = true;
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  };
}
