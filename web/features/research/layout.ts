export interface Point {
  x: number;
  y: number;
}
export const WIDTH = 920;
export const HEIGHT = 600;
const clamp = (value: number, max: number) => Math.min(max - 28, Math.max(28, value));
export const inside = ({ x, y }: Point): Point => ({ x: clamp(x, WIDTH), y: clamp(y, HEIGHT) });

/**
 * Places connected nodes near each other: all nodes push each other away, edges pull like springs. It starts from
 * a spiral, not from random points, so the same data always gives the same picture.
 */
export function layout(ids: string[], edges: { source: string; target: string }[]): Map<string, Point> {
  const points: Point[] = ids.map((_, i) => {
    const angle = i * 2.399963;
    const radius = 14 * Math.sqrt(i + 1);
    return { x: WIDTH / 2 + radius * Math.cos(angle) * 1.4, y: HEIGHT / 2 + radius * Math.sin(angle) };
  });
  const index = new Map(ids.map((id, i) => [id, i]));
  const springs = edges.flatMap(({ source, target }) => {
    const [a, b] = [index.get(source), index.get(target)];
    return a === undefined || b === undefined || a === b ? [] : [[a, b] as const];
  });
  const links = ids.map(() => 0);
  for (const [a, b] of springs) {
    links[a] += 1;
    links[b] += 1;
  }
  const rounds = 260;
  for (let round = 0; round < rounds; round += 1) {
    const heat = 24 * (1 - round / rounds) + 0.5;
    const moves = points.map(({ x, y }) => ({ x: (WIDTH / 2 - x) * 0.035, y: (HEIGHT / 2 - y) * 0.05 }));
    const push = (a: number, b: number, force: (distance: number) => number) => {
      const [dx, dy] = [points[b].x - points[a].x, points[b].y - points[a].y];
      const distance = Math.max(Math.hypot(dx, dy), 1);
      const strength = force(distance) / distance;
      moves[a].x -= dx * strength;
      moves[a].y -= dy * strength;
      moves[b].x += dx * strength;
      moves[b].y += dy * strength;
    };
    for (let a = 0; a < points.length; a += 1) {
      for (let b = a + 1; b < points.length; b += 1) push(a, b, (distance) => 1500 / distance);
    }
    for (const [a, b] of springs) push(a, b, (distance) => ((70 - distance) * 0.12) / Math.sqrt(Math.min(links[a], links[b])));
    points.forEach((point, i) => {
      const length = Math.max(Math.hypot(moves[i].x, moves[i].y), 0.01);
      const step = Math.min(length, heat) / length;
      points[i] = { x: point.x + moves[i].x * step, y: point.y + moves[i].y * step };
    });
  }
  // Stretch or shrink the result to the size of the map.
  const fit = (values: number[], size: number) => {
    const [low, high] = [Math.min(...values), Math.max(...values)];
    return (value: number) => (high > low ? 36 + ((value - low) / (high - low)) * (size - 72) : size / 2);
  };
  const [x, y] = [fit(points.map((point) => point.x), WIDTH), fit(points.map((point) => point.y), HEIGHT)];
  return new Map(ids.map((id, i) => [id, { x: x(points[i].x), y: y(points[i].y) }]));
}
