import { describe as group, expect, it } from "vitest";
import { describe as explain, message, ApiError } from "@/lib/api/client";
import { readFlow, safePath } from "@/lib/auth/server";
import { CATEGORIES, route } from "@/lib/categories";
import { count, duration, fromLocalInput, number, percent, slugify, toLocalInput, words } from "@/lib/format";
import { HEIGHT, WIDTH, layout } from "@/features/research/layout";

group("formats", () => {
  it("shows at most two units of a duration", () => {
    expect([0, 59, 61, 3600, 3661, 90_061].map(duration)).toEqual(["0 s", "59 s", "1 min 1 s", "1 h", "1 h 1 min", "1 d 1 h"]);
    expect(duration(null)).toBe("–");
  });
  it("shows numbers, shares and counts", () => {
    expect(number(1234.56)).toBe("1,234.6");
    expect(percent(0.547)).toBe("54.7%");
    expect([count(1, "point"), count(2, "point")]).toEqual(["1 point", "2 points"]);
  });
  it("makes readable words and short names", () => {
    expect(words("lab_admin")).toBe("Lab admin");
    expect(slugify("  Réseaux & Co. ")).toBe("re-seaux-co");
  });
  it("keeps the moment when a form shows it in local time", () => {
    const moment = "2026-12-24T10:15:00.000Z";
    expect(fromLocalInput(toLocalInput(moment))).toBe(moment);
    expect(fromLocalInput("")).toBeNull();
  });
});

group("sign-in", () => {
  it.each([
    ["/labs?x=1", "/labs?x=1"], [null, "/dashboard"], ["https://evil.example", "/dashboard"], ["//evil.example", "/dashboard"],
    ["/\\evil.example", "/dashboard"], ["/\t/evil.example", "/dashboard"], ["/auth/logout", "/dashboard"], ["javascript:alert(1)", "/dashboard"],
  ])("continues at %s only on this website", (given, expected) => expect(safePath(given)).toBe(expected));
  it("refuses a damaged flow cookie", () => {
    expect(readFlow(undefined)).toBeNull();
    expect(readFlow('{"state":"a"}')).toBeNull();
    expect(readFlow('{"state":"a","verifier":"b","next":"//evil.example"}')).toEqual({ state: "a", verifier: "b", next: "/dashboard" });
  });
});

group("errors of the API", () => {
  it("shows the sentence of the API or the fields of invalid input", () => {
    expect(explain(409, { detail: "The team is full." })).toBe("The team is full.");
    expect(explain(422, { detail: [{ loc: ["body", "start_at"], msg: "Field required" }] })).toBe("Start at: Field required");
    expect(explain(500, null)).toMatch(/try again/i);
  });
  it("explains a lost connection", () => {
    expect(message(new TypeError("Failed to fetch"))).toMatch(/cannot be reached/);
    expect(message(new ApiError(404, "Not found"))).toBe("Not found");
  });
});

group("categories", () => {
  it("have their own code and colour", () => {
    expect(new Set(CATEGORIES.map(({ code }) => code)).size).toBe(10);
    expect(new Set(CATEGORIES.map(({ key }) => key)).size).toBe(10);
    expect(route("Something new").code).toHaveLength(2);
  });
});

group("graph layout", () => {
  const ids = ["a", "b", "c", "d", "alone"];
  const edges = [{ source: "a", target: "b" }, { source: "b", target: "c" }, { source: "c", target: "missing" }];
  it("gives the same places for the same data, inside the map", () => {
    const places = layout(ids, edges);
    expect(places).toEqual(layout(ids, edges));
    for (const { x, y } of places.values()) {
      expect(x).toBeGreaterThan(0);
      expect(x).toBeLessThan(WIDTH);
      expect(y).toBeGreaterThan(0);
      expect(y).toBeLessThan(HEIGHT);
    }
  });
  it("accepts no nodes", () => expect(layout([], []).size).toBe(0));
});
