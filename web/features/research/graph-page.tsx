"use client";
import { useMemo, useRef, useState, type PointerEvent } from "react";
import { Field, Select } from "@/components/ui/field";
import { Details, PageHeader, Section } from "@/components/ui/page";
import { Empty, Load, Skeleton } from "@/components/ui/states";
import { HEIGHT, WIDTH, inside, layout, type Point } from "@/features/research/layout";
import type { Schema } from "@/lib/api/client";
import { useApi } from "@/lib/api/hooks";
import { route } from "@/lib/categories";
import { moment, number, words } from "@/lib/format";

type Node = Schema["GraphNode"];
const TYPES = { category: "Categories", challenge: "Challenges", skill: "Skills" } as const;
const RELATIONS: Record<string, string> = { requires: "Trains", in: "Belongs to", co_solved: "Solved by the same people", step: "Next in a path" };

/** The type shows as a shape, so it does not depend on colour: sign, circle or diamond. */
function Shape({ node }: { node: Pick<Node, "type" | "label"> }) {
  if (node.type === "category") {
    const { code, color } = route(node.label);
    return (
      <>
        <rect x={-15} y={-11} width={30} height={22} rx={3} style={{ fill: color }} />
        <text textAnchor="middle" y={4.5} className="text-[12px] font-extrabold" style={{ fill: "var(--on-route)" }}>{code}</text>
      </>
    );
  }
  const look = { fill: node.type === "challenge" ? "var(--ink)" : "var(--surface)", stroke: "var(--ink)", strokeWidth: 2 };
  return node.type === "challenge" ? <circle r={6} style={look} /> : <rect x={-5} y={-5} width={10} height={10} transform="rotate(45)" style={look} />;
}

function Graph({ graph }: { graph: Schema["ResearchGraphOut"] }) {
  const { nodes, edges } = graph;
  const placed = useMemo(() => layout(nodes.map(({ id }) => id), edges), [nodes, edges]);
  const [moved, setMoved] = useState<ReadonlyMap<string, Point>>(new Map());
  const [chosen, setChosen] = useState<string | null>(null);
  const [hovered, setHovered] = useState<string | null>(null);
  const [relation, setRelation] = useState("");
  const drag = useRef<{ id: string; dx: number; dy: number } | null>(null);
  const svg = useRef<SVGSVGElement>(null);
  const where = (id: string) => moved.get(id) ?? placed.get(id) ?? { x: 0, y: 0 };
  const shown = relation ? edges.filter((edge) => edge.relation === relation) : edges;
  const strongest = Math.max(1, ...edges.map(({ weight }) => weight));
  const focus = hovered ?? chosen;
  const near = new Set(focus ? [focus, ...shown.flatMap(({ source, target }) => (source === focus ? [target] : target === focus ? [source] : []))] : []);
  const node = nodes.find(({ id }) => id === chosen);
  const byId = new Map(nodes.map((entry) => [entry.id, entry]));
  const links = edges.filter(({ source, target }) => source === chosen || target === chosen);

  const pointer = (event: PointerEvent): Point => {
    const matrix = svg.current?.getScreenCTM()?.inverse();
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix);
    return { x: point.x, y: point.y };
  };
  const start = (id: string) => (event: PointerEvent<SVGGElement>) => {
    const [at, from] = [pointer(event), where(id)];
    drag.current = { id, dx: at.x - from.x, dy: at.y - from.y };
    event.currentTarget.setPointerCapture(event.pointerId);
    setChosen(id);
  };
  const move = (event: PointerEvent<SVGGElement>) => {
    const held = drag.current;
    if (!held) return;
    const at = pointer(event);
    setMoved((known) => new Map(known).set(held.id, inside({ x: at.x - held.dx, y: at.y - held.dy })));
  };
  const end = () => {
    drag.current = null;
  };

  return (
    <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_18rem]">
      <div>
        <div className="mb-3 flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
          {(Object.keys(TYPES) as (keyof typeof TYPES)[]).map((type) => (
            <span key={type} className="flex items-center gap-2">
              <svg viewBox="-16 -12 32 24" className="h-5 w-7" aria-hidden><Shape node={{ type, label: "Linux" }} /></svg>
              {TYPES[type]} <span className="nums text-muted">{nodes.filter((entry) => entry.type === type).length}</span>
            </span>
          ))}
          <span className="text-muted">Drag a node to move it.</span>
        </div>
        <svg ref={svg} viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label="Map of categories, challenges and skills. The same data can be read with the list next to it." className="panel w-full touch-pan-y">
          {shown.map(({ source, target, relation: kind, weight }) => {
            const [a, b] = [where(source), where(target)];
            const lit = !focus || source === focus || target === focus;
            return <line key={`${source} ${target} ${kind}`} x1={a.x} y1={a.y} x2={b.x} y2={b.y} style={{ stroke: "var(--line-strong)" }} strokeWidth={1 + (2 * weight) / strongest} strokeDasharray={kind === "co_solved" ? "4 3" : undefined} opacity={lit ? 0.75 : 0.1} />;
          })}
          {nodes.map((entry) => {
            const { x, y } = where(entry.id);
            const lit = !focus || near.has(entry.id);
            return (
              <g key={entry.id} transform={`translate(${x} ${y})`} opacity={lit ? 1 : 0.2} className="cursor-grab touch-none active:cursor-grabbing"
                onPointerDown={start(entry.id)} onPointerMove={move} onPointerUp={end} onPointerCancel={end}
                onPointerEnter={() => setHovered(entry.id)} onPointerLeave={() => setHovered(null)}>
                <title>{entry.label}</title>
                <circle r={16} fill="transparent" />
                {entry.id === chosen ? <circle r={entry.type === "category" ? 21 : 12} fill="none" style={{ stroke: "var(--signal)" }} strokeWidth={5} /> : null}
                <Shape node={entry} />
                {focus && near.has(entry.id) ? (
                  <text y={-15} textAnchor={x < 90 ? "start" : x > WIDTH - 90 ? "end" : "middle"} className="pointer-events-none text-[13px] font-bold" style={{ fill: "var(--ink)", stroke: "var(--surface)", strokeWidth: 4, paintOrder: "stroke" }}>{entry.label}</text>
                ) : null}
              </g>
            );
          })}
        </svg>
      </div>
      <div className="grid content-start gap-5">
        <Field label="Show links">
          <Select value={relation} onChange={(event) => setRelation(event.target.value)}>
            <option value="">All ({number(edges.length)})</option>
            {[...new Set(edges.map((edge) => edge.relation))].map((kind) => <option key={kind} value={kind}>{RELATIONS[kind] ?? words(kind)} ({number(edges.filter((edge) => edge.relation === kind).length)})</option>)}
          </Select>
        </Field>
        <Field label="Look at">
          <Select value={chosen ?? ""} onChange={(event) => setChosen(event.target.value || null)}>
            <option value="">Nothing chosen</option>
            {(Object.keys(TYPES) as (keyof typeof TYPES)[]).map((type) => (
              <optgroup key={type} label={TYPES[type]}>{nodes.filter((entry) => entry.type === type).map(({ id, label }) => <option key={id} value={id}>{label}</option>)}</optgroup>
            ))}
          </Select>
        </Field>
        {node ? (
          <Section title={node.label}>
            <Details items={Object.entries(node.meta as Record<string, unknown>).filter(([, value]) => value !== null && typeof value !== "object").map(([key, value]) => [words(key), String(value)])} />
            <h3 className="mt-4 mb-1">Linked with</h3>
            <ul className="max-h-72 overflow-y-auto text-sm">
              {links.map(({ source, target, relation: kind }) => {
                const other = byId.get(source === chosen ? target : source);
                return other ? (
                  <li key={`${source} ${target} ${kind}`} className="py-1"><button type="button" className="link text-left" onClick={() => setChosen(other.id)}>{other.label}</button> <span className="text-muted">{RELATIONS[kind] ?? words(kind)}</span></li>
                ) : null;
              })}
            </ul>
          </Section>
        ) : null}
      </div>
    </div>
  );
}

export function GraphPage() {
  const graph = useApi("/api/v1/research/graph");
  return (
    <>
      <PageHeader back={{ href: "/research", label: "Research" }} title="Knowledge graph">How categories, challenges and skills hang together{graph.data ? `, as of ${moment(graph.data.generated_at)}` : ""}.</PageHeader>
      <Load from={graph} skeleton={<Skeleton className="h-[34rem]" />}>
        {(data) => data.nodes.length === 0 ? <Empty title="Nothing to draw yet">The graph needs published challenges.</Empty> : <Graph graph={data} />}
      </Load>
    </>
  );
}
