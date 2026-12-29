/** Errors in the code of the window go to the log of the application: a packaged one has no console to look at. */
import { api } from "../ipc/api";

/** An error in a loop must not fill the log. */
const MOST = 50;

function words(reason: unknown): string {
  if (!(reason instanceof Error)) return String(reason);
  // Not every web view puts the message into the stack.
  return reason.stack?.includes(reason.message) ? reason.stack : `${reason.name}: ${reason.message}\n${reason.stack ?? ""}`;
}

/** Starts to listen and gives the function that stops it. */
export function logWindowErrors(target: Pick<Window, "addEventListener" | "removeEventListener"> = window): () => void {
  let left = MOST;
  const tell = (reason: unknown) => {
    if (left-- > 0) void api.logWindowError(words(reason));
  };
  const onError = (event: ErrorEvent) => tell(event.error ?? event.message);
  const onRejection = (event: PromiseRejectionEvent) => tell(event.reason);
  target.addEventListener("error", onError);
  target.addEventListener("unhandledrejection", onRejection);
  return () => {
    target.removeEventListener("error", onError);
    target.removeEventListener("unhandledrejection", onRejection);
  };
}
