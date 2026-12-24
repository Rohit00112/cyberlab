import type { FormEvent } from "react";

/** Reads a submitted form. Empty optional fields become `null`, as the API expects. */
export function formOf(event: FormEvent<HTMLFormElement>) {
  event.preventDefault();
  const data = new FormData(event.currentTarget);
  const text = (name: string) => String(data.get(name) ?? "").trim();
  return {
    element: event.currentTarget,
    text,
    maybe: (name: string) => text(name) || null,
    number: (name: string) => (text(name) ? Number(text(name)) : null),
    checked: (name: string) => data.has(name),
    /** One entry per line, or separated by commas. */
    list: (name: string) => text(name).split(/[\n,]/).map((item) => item.trim()).filter(Boolean),
  };
}
