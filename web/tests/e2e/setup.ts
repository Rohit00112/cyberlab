import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

/** Fills the platform once and keeps the IDs for the tests. */
export default async function setup() {
  const { fill } = await import(pathToFileURL(resolve("../tests/support/demo.mjs")).href);
  process.env.DEMO = JSON.stringify(Object.fromEntries(Object.entries<{ id: string }>(await fill()).map(([name, { id }]) => [name, id])));
}
