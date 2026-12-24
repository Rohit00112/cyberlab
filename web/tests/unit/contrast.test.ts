import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { CATEGORIES } from "@/lib/categories";

const css = readFileSync("app/globals.css", "utf8");
const block = (selector: string) => {
  const start = css.indexOf(`${selector} {`);
  return Object.fromEntries([...css.slice(start, css.indexOf("}", start)).matchAll(/--([\w-]+): (#[0-9a-f]{6});/g)].map(([, name, value]) => [name, value]));
};
const light = block(":root");
const themes = { light, dark: { ...light, ...block(".dark") } };

const luminance = (hex: string) =>
  [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
    .map((part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4))
    .reduce((sum, part, index) => sum + part * [0.2126, 0.7152, 0.0722][index], 0);
const contrast = (one: string, other: string) => {
  const [low, high] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
};

const SURFACES = ["ground", "surface", "raised", "sunken"];
/** Text needs 4.5:1. The outline of a control and of the focus needs 3:1 (WCAG 1.4.3 and 1.4.11). */
const TEXT: [string, string][] = [
  ...["ink", "muted"].flatMap((text) => SURFACES.map((ground): [string, string] => [text, ground])),
  ["on-signal", "signal"], ["on-signal", "signal-hover"],
  ...["good", "warn", "bad", "info"].flatMap((state): [string, string][] => [[state, `${state}-soft`], [state, "surface"], [state, "raised"], ["ink", `${state}-soft`]]),
  ...CATEGORIES.map(({ key }): [string, string] => ["on-route", `route-${key}`]),
];
const PARTS: [string, string][] = [
  ...["line-strong", "focus"].flatMap((part) => ["ground", "surface", "raised"].map((ground): [string, string] => [part, ground])),
  ...CATEGORIES.map(({ key }): [string, string] => [`route-${key}`, "surface"]),
];

describe.each(Object.entries(themes))("%s theme", (_, tokens) => {
  it.each(TEXT)("%s can be read on %s", (text, ground) => expect(contrast(tokens[text], tokens[ground])).toBeGreaterThanOrEqual(4.5));
  it.each(PARTS)("%s can be seen on %s", (part, ground) => expect(contrast(tokens[part], tokens[ground])).toBeGreaterThanOrEqual(3));
});
