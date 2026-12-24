"use client";
import { useEffect, useState } from "react";

/** The value after typing has paused, so a search does not send one request per letter. */
export function useDelayed<T>(value: T, pause = 300): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), pause);
    return () => clearTimeout(timer);
  }, [value, pause]);
  return settled;
}
