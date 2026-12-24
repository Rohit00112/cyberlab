import { CATEGORIES } from "@/lib/categories";

const [WIDTH, HEIGHT] = [1200, 620];
const LINE = 9;
const RIGHT = 980;

/** Ten lines arrive side by side, turn upwards one after the other and end at the name of a category. */
const LINES = CATEGORIES.map((category, i) => {
  const [from, to] = [474 + i * 13, 40 + i * 58];
  const turn = 470 + i * 5.4;
  const top = turn + Math.abs(from - to);
  return { ...category, to, path: `M0 ${from} H${turn} L${top} ${to} H${RIGHT}`, top };
});
const STOPS = [0.18, 0.5, 0.82];

export function RangeMap() {
  return (
    <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label={`Map with ten lines: ${CATEGORIES.map(({ name }) => name).join(", ")}`} className="block w-full">
      {LINES.map(({ key, path }) => <path key={key} d={path} fill="none" strokeWidth={LINE} strokeLinejoin="round" style={{ stroke: `var(--route-${key})` }} />)}
      <g strokeWidth={4} style={{ fill: "var(--surface)", stroke: "var(--ink)" }}>
        <rect x={196} y={462} width={30} height={141} rx={15} />
        {LINES.flatMap(({ key, to, top }) => STOPS.map((share) => <circle key={`${key}${share}`} cx={top + (RIGHT - top) * share} cy={to} r={7.5} strokeWidth={3.5} />))}
      </g>
      {LINES.map(({ key, name, code, to }) => (
        <g key={key}>
          <rect x={RIGHT - 4} y={to - 18} width={46} height={36} rx={4} style={{ fill: `var(--route-${key})` }} />
          <text x={RIGHT + 19} y={to + 7} textAnchor="middle" className="text-[19px] font-extrabold" style={{ fill: "var(--on-route)" }}>{code}</text>
          <text x={RIGHT + 54} y={to + 6} className="text-[18px] font-bold" style={{ fill: "var(--ink)" }}>{name}</text>
        </g>
      ))}
    </svg>
  );
}

/** The same lines on a phone: one below the other, each running in from the edge. */
export function RangeList() {
  return (
    <ul className="grid gap-2.5">
      {CATEGORIES.map(({ key, name, code }, i) => (
        <li key={key} className="flex items-center">
          <span aria-hidden className="h-2" style={{ width: `${2.5 + i * 0.9}rem`, background: `var(--route-${key})` }} />
          <span aria-hidden className="grid h-8 w-10 place-items-center rounded-md font-extrabold text-[var(--on-route)]" style={{ background: `var(--route-${key})` }}>{code}</span>
          <span className="ml-3 font-bold">{name}</span>
        </li>
      ))}
    </ul>
  );
}
