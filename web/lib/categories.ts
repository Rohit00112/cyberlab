/** The ten challenge categories. Each one is a line on the range map, with its own code and colour. */
export const CATEGORIES = [
  { name: "Linux", code: "LX", key: "linux" },
  { name: "Networking", code: "NW", key: "networking" },
  { name: "Web Security", code: "WB", key: "web" },
  { name: "Cryptography", code: "CR", key: "crypto" },
  { name: "Digital Forensics", code: "DF", key: "forensics" },
  { name: "OSINT", code: "OS", key: "osint" },
  { name: "System Security", code: "SY", key: "system" },
  { name: "Blue Team", code: "BT", key: "blue" },
  { name: "Secure Coding", code: "SC", key: "secure" },
  { name: "Cloud Security", code: "CL", key: "cloud" },
] as const;

export interface Route {
  name: string;
  code: string;
  color: string;
}

/** A category that is not in the list still gets a readable code. */
export function route(category: string): Route {
  const known = CATEGORIES.find((entry) => entry.name === category);
  return {
    name: category,
    code: known?.code ?? (category.replace(/[^a-z]/gi, "").slice(0, 2).toUpperCase() || "–"),
    color: `var(--route-${known?.key ?? "system"})`,
  };
}
