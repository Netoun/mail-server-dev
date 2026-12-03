import { useEffect, useRef, useState } from "preact/hooks";
import { deleteAllButton } from "./delete-all-button.css";

const CONFIRM_WINDOW_MS = 2000;

type DeleteAllButtonProps = {
  onConfirm: () => void;
};

/** The first click arms the button; a second click within 2 s deletes, otherwise it disarms. */
export const DeleteAllButton = ({ onConfirm }: DeleteAllButtonProps) => {
  const [armed, setArmed] = useState(false);
  const timeoutRef = useRef<number | null>(null);

  useEffect(
    () => () => {
      if (timeoutRef.current) clearTimeout(timeoutRef.current);
    },
    [],
  );

  const handleClick = () => {
    if (timeoutRef.current) clearTimeout(timeoutRef.current);
    if (armed) {
      setArmed(false);
      onConfirm();
      return;
    }
    setArmed(true);
    timeoutRef.current = window.setTimeout(() => setArmed(false), CONFIRM_WINDOW_MS);
  };

  return (
    <button type="button" class={deleteAllButton} data-armed={armed} onClick={handleClick}>
      {armed ? "Click again to confirm" : "Delete all emails"}
    </button>
  );
};
