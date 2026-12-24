const DAY = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });
const MOMENT = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
const TIME = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });
const NUMBER = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 1 });

type When = string | null | undefined;
const show = (format: Intl.DateTimeFormat, value: When) => (value ? format.format(new Date(value)) : "–");

export const day = (value: When) => show(DAY, value);
export const moment = (value: When) => show(MOMENT, value);
export const time = (value: When) => show(TIME, value);
export const number = (value: number | null | undefined) => (value == null ? "–" : NUMBER.format(value));
export const percent = (share: number | null | undefined) => (share == null ? "–" : `${NUMBER.format(share * 100)}%`);
export const count = (value: number, one: string, many = `${one}s`) => `${number(value)} ${value === 1 ? one : many}`;

export function duration(seconds: number | null | undefined): string {
  if (seconds == null) return "–";
  const whole = Math.max(0, Math.round(seconds));
  const units = [[86400, "d"], [3600, "h"], [60, "min"], [1, "s"]] as const;
  const first = units.findIndex(([size]) => whole >= size);
  if (first === -1) return "0 s";
  const parts: string[] = [];
  let left = whole;
  for (const [size, name] of units.slice(first, first + 2)) {
    if (left >= size) parts.push(`${Math.floor(left / size)} ${name}`);
    left %= size;
  }
  return parts.join(" ");
}

/** `lab_admin` becomes `Lab admin`. */
export const words = (value: string) => {
  const text = value.replaceAll(/[_-]+/g, " ").trim();
  return text.charAt(0).toUpperCase() + text.slice(1);
};
/** `Digital forensics` becomes `digital-forensics`. */
export const slugify = (value: string) =>
  value.normalize("NFKD").toLowerCase().replaceAll(/[^a-z0-9]+/g, "-").replaceAll(/^-+|-+$/g, "");

/** The form of an `<input type="datetime-local">`, in the time zone of the person. */
export function toLocalInput(value: When): string {
  if (!value) return "";
  const date = new Date(value);
  return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}
export const fromLocalInput = (value: string) => (value ? new Date(value).toISOString() : null);
