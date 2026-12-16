import { create } from "zustand";

/** Whether the inbox's event stream is connected: new mail only shows up live while it is. Starts
 * true, so the header does not flash a disconnected state while the stream opens. */
export const useLiveStore = create<{ live: boolean }>(() => ({ live: true }));
