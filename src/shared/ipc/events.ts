/** Events that the backend sends without being asked. */

type Stop = () => void;

let failed: (event: string, error: string) => void = () => {};

/** Who hears that an event will never arrive. Without it the window would show old values as if they were new. */
export function onListenFailure(handler: (event: string, error: string) => void) {
  failed = handler;
}

async function subscribe<T>(event: string, handler: (payload: T) => void): Promise<Stop> {
  try {
    const { isTauri } = await import("@tauri-apps/api/core");
    if (!isTauri()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return await listen<T>(event, (e) => handler(e.payload));
  } catch (e) {
    failed(event, e instanceof Error ? e.message : String(e));
    return () => {};
  }
}

export const listenScanTick = (handler: (payload: unknown) => void) =>
  subscribe("plc://scan-tick", handler);

export const listenMemory = (handler: (payload: unknown) => void) =>
  subscribe("plc://memory", handler);

export const listenFault = (handler: (payload: unknown) => void) =>
  subscribe("plc://fault", handler);

/** The window was asked to close while Rust knows of unsaved edits. */
export const listenCloseRequested = (handler: () => void) =>
  subscribe("app://close-requested", () => handler());

/** What the worker for TIA Portal is doing. */
export const listenTiaStage = (handler: (stage: string) => void) =>
  subscribe<string>("tia://stage", handler);

export const listenUpdateProgress = (handler: (downloaded: number, total: number | null) => void) =>
  subscribe<{ downloaded: number; total: number | null }>("app://update-progress", (p) =>
    handler(p.downloaded, p.total),
  );
