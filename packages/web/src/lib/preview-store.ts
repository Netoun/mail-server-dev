import { create } from "zustand";

// The mail page unmounts while the next mail loads, so its preview options live here to survive
// a mail change. In memory only: a reload starts from a full-width, light preview again.
interface PreviewState {
  width: string;
  dark: boolean;
  setWidth: (width: string) => void;
  toggleDark: () => void;
}

export const usePreviewStore = create<PreviewState>((set) => ({
  width: "100%",
  dark: false,
  setWidth: (width) => set({ width }),
  toggleDark: () => set((state) => ({ dark: !state.dark })),
}));
