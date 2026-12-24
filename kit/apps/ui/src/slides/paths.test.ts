import { expect, test } from "vitest";
import { corner, drawnPath, freehand, held, nearest, onSlide, simplified, toggled, withNode, withoutNode } from "./paths";

const at = (x: number, y: number) => ({ x, y });
const bent = [corner(at(0, 0)), corner(at(100, 0)), corner(at(100, 100))];

test("a line drawn by hand keeps the points that matter", () => {
  const points = Array.from({ length: 21 }, (_, step) => at(step * 5, step % 2 ? 0.5 : 0));
  expect(simplified(points, 1)).toEqual([at(0, 0), at(100, 0)]);
  expect(simplified([at(0, 0), at(50, 40), at(100, 0)], 1)).toHaveLength(3);
});

test("a line that comes back to its start is closed, and smooth all round", () => {
  const circle = Array.from({ length: 41 }, (_, step) => at(100 * Math.cos((step * Math.PI) / 20), 100 * Math.sin((step * Math.PI) / 20)));
  const { nodes, closed } = freehand(circle, 2, 10);
  expect(closed).toBe(true);
  expect(nodes.length).toBeLessThan(30);
  expect(nodes.every((node) => node.before && node.after)).toBe(true);
  expect(freehand(circle.slice(0, 20), 2, 10).closed).toBe(false);
});

test("a node added in a curve does not change it", () => {
  const arch = [{ ...corner(at(0, 0)), after: at(0, -40) }, { ...corner(at(100, 0)), before: at(0, -40) }];
  const more = withNode(arch, 0, 0.5);
  expect(more).toHaveLength(3);
  expect(more[1]!.point).toEqual(at(50, -30));
  expect(nearest(more, false, at(50, -31))!.away).toBeLessThan(3);
  // On the piece that closes the path, it goes at the end.
  expect(withNode(bent, 2, 0.5).at(-1)!.point).toEqual(at(50, 50));
});

test("nodes are taken away down to two, made curves and corners again", () => {
  expect(withoutNode(bent, 1)).toHaveLength(2);
  expect(withoutNode(bent.slice(1), 0)).toBeNull();
  const curved = toggled(bent, 1, false);
  expect(curved[1]!.before && curved[1]!.after).toBeTruthy();
  expect(toggled(curved, 1, false)).toEqual(bent);
});

test("a handle rotates the one across from it, unless it is moved alone", () => {
  const node = [{ point: at(0, 0), before: at(-10, 0), after: at(20, 0) }];
  expect(held(node, { rank: 0, part: "after" }, at(0, 30), false)[0]!.before!.y).toBeCloseTo(-10);
  expect(held(node, { rank: 0, part: "after" }, at(0, 30), true)[0]!.before).toEqual(at(-10, 0));
  expect(held(node, { rank: 0, part: "point" }, at(5, 5), false)[0]!.point).toEqual(at(5, 5));
});

test("nodes in fractions of a box are put on the slide, and drawn", () => {
  const nodes = onSlide([{ point: at(0.5, 1), before: null, after: at(0.1, 0) }], { x: 100, y: 50, width: 200, height: 40 });
  expect(nodes).toEqual([{ point: at(200, 90), before: null, after: at(20, 0) }]);
  expect(drawnPath(bent.slice(0, 2), false)).toBe("M 0 0 C 0 0 100 0 100 0");
  expect(drawnPath([], true)).toBe("");
});
