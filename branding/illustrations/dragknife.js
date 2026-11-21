/**
 * Drag knife: a vinyl cutter's blade holder above a sheet of vinyl on the
 * gridded mat. The blade trails behind the holder's axis by its offset, so at
 * each sharp corner of the design the axis swings round the corner while the
 * tip stays put: the dim trail of the axis shows those loops. The pointer,
 * projected onto the sheet, picks the nearest point of the design; the tip
 * rides there on a spring and the line cut so far takes the bright stroke. At
 * rest the cut has just turned the third corner. The slider is the offset.
 *
 * The pattern: a continuous position on a fixed path (as Waterjet), one spring
 * on the fraction done, a hit test on the sheet (which never moves).
 */
const {
  Cam, circ, clamp, facing, fit, open, prism, proj, rings, unproj, seg,
  spring, stepS, mk, pointer, put, register, disposer, solid,
} = HL;

const MX = 150, MY = 120, MZ = -3, PT = 1.2, REST = 0.66;
// The design: a sharp-cornered panel, cut from the middle of its left side.
const DESIGN = [[40, 60], [40, 32], [112, 32], [112, 88], [40, 88], [40, 60]];
// The holder, bottom to top: [radius, z0, z1] above the sheet. The blade's collar, the body, the cap.
const HOLD = [[1.6, 3, 11], [6.2, 11, 40], [7.4, 40, 47]];

const dirOf = (a, b) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1; return [(b[0] - a[0]) / l, (b[1] - a[1]) / l]; };

/** The machine's moves for an offset: lines (the tip cuts) and turns (the tip stays, the axis swings). */
function machine(off) {
  const parts = [];
  let d = 0, u = 0;
  for (let i = 1; i < DESIGN.length; i++) {
    const a = DESIGN[i - 1], b = DESIGN[i], dir = dirOf(a, b), len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (i > 1) {
      const prev = dirOf(DESIGN[i - 2], a), a0 = Math.atan2(prev[1], prev[0]);
      let da = Math.atan2(dir[1], dir[0]) - a0;
      while (da > Math.PI) da -= 2 * Math.PI;
      while (da < -Math.PI) da += 2 * Math.PI;
      parts.push({ turn: true, c: a, a0, da, d, u, len: off * Math.abs(da) });
      u += off * Math.abs(da);
    }
    parts.push({ turn: false, a, dir, d, u, len });
    d += len; u += len;
  }
  return { parts, L: u, off };
}

/** Where the tip and the axis are at machine distance u, and the axis trail up to there. */
function state(M, u) {
  const trail = [];
  let tip = DESIGN[0], axis = null, cutD = 0;
  for (const p of M.parts) {
    const t = clamp((u - p.u) / (p.len || 1), 0, 1);
    if (p.turn) {
      const n = 8, upto = Math.max(1, Math.ceil(n * t));
      for (let k = 0; k <= upto; k++) {
        const ang = p.a0 + p.da * Math.min(t, k / n);
        trail.push([p.c[0] + M.off * Math.cos(ang), p.c[1] + M.off * Math.sin(ang)]);
      }
      tip = p.c;
      const ang = p.a0 + p.da * t;
      axis = [p.c[0] + M.off * Math.cos(ang), p.c[1] + M.off * Math.sin(ang)];
    } else {
      tip = [p.a[0] + p.dir[0] * p.len * t, p.a[1] + p.dir[1] * p.len * t];
      axis = [tip[0] + p.dir[0] * M.off, tip[1] + p.dir[1] * M.off];
      trail.push([p.a[0] + p.dir[0] * M.off, p.a[1] + p.dir[1] * M.off], axis);
      cutD = p.d + p.len * t;
    }
    if (u <= p.u + p.len) break;
  }
  return { tip, axis, trail, cutD };
}

/** The design's points from its start to distance d. */
function cutTo(d) {
  const out = [DESIGN[0]];
  let acc = 0;
  for (let i = 1; i < DESIGN.length; i++) {
    const a = DESIGN[i - 1], b = DESIGN[i], len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (acc + len >= d) { const t = (d - acc) / len; out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]); break; }
    out.push(b); acc += len;
  }
  return out;
}

/** The machine distance at which the tip reaches the design's point nearest to q. */
function nearest(M, q) {
  let best = 1e9, bu = 0;
  for (const p of M.parts) {
    if (p.turn) continue;
    const t = clamp(((q[0] - p.a[0]) * p.dir[0] + (q[1] - p.a[1]) * p.dir[1]) / p.len, 0, 1);
    const dist = Math.hypot(p.a[0] + p.dir[0] * p.len * t - q[0], p.a[1] + p.dir[1] * p.len * t - q[1]);
    if (dist < best) { best = dist; bu = p.u + p.len * t; }
  }
  return bu;
}

function mount({ stage, svg, read }, value) {
  const bag = disposer();
  const C = Cam(45, 0.5, 1.75);
  const top = PT + HOLD[HOLD.length - 1][2];
  fit(C, [[0, 0, MZ], [MX, 0, MZ], [0, MY, MZ], [MX, MY, MZ], [26, 20, top], [126, 20, top], [26, 100, top], [126, 100, top]], 200, 166);
  const P = proj(C), front = facing(C);
  let M = machine(value), drawn = "";
  const sp = spring(REST, { eps: 0.0005 });

  const g = mk("g", {}, svg);
  const [mr, mi] = rings(0, 0, MX, MY, 5, 1.6);
  put(solid(g), prism(P, front, mr, mi, MZ, 0));
  // The mat's grid, on its face; the sheet covers what lies under it.
  const grid = [];
  for (let x = 15; x < MX; x += 15) grid.push(seg(P(x, 4, 0), P(x, MY - 4, 0)));
  for (let y = 15; y < MY; y += 15) grid.push(seg(P(4, y, 0), P(MX - 4, y, 0)));
  mk("path", { class: "lo nf", d: grid.join(" ") }, g);
  const [sr, si] = rings(22, 18, 130, 102, 2, 0.8);
  put(solid(g), prism(P, front, sr, si, 0, PT));

  const on = (q) => P(q[0], q[1], PT);
  mk("path", { class: "dash nf", d: open(DESIGN.map(on)) }, g);
  const trail = mk("path", { class: "nf" }, g);
  const cut = mk("path", { class: "hi nf" }, g);
  const blade = mk("path", { class: "sil nf" }, g);
  const holder = HOLD.map(() => solid(g));
  const shells = HOLD.map(([R]) => [circ(R, 32), circ(R - 0.7, 32)]);

  function draw() {
    const key = `${sp.x}|${M.off}`;
    if (key === drawn) return;
    drawn = key;
    const S = state(M, sp.x * M.L);
    trail.setAttribute("d", open(S.trail.map(on)));
    cut.setAttribute("d", open(cutTo(Math.max(0.5, S.cutD)).map(on)));
    blade.setAttribute("d", seg(P(S.tip[0], S.tip[1], PT), P(S.axis[0], S.axis[1], PT + HOLD[0][1])));
    const move = (ring) => ring.map((q) => ({ ...q, u: q.u + S.axis[0], v: q.v + S.axis[1] }));
    HOLD.forEach(([, z0, z1], k) => put(holder[k], prism(P, front, move(shells[k][0]), move(shells[k][1]), PT + z0, PT + z1)));
  }

  const B = register(stage, (dt) => {
    const m = stepS(sp, dt);
    draw();
    return m;
  });
  bag.add(B.unregister);

  let over = null;
  function retarget() {
    if (over) {
      sp.t = nearest(M, over) / M.L;
      read.textContent = `cut ${Math.round(100 * sp.t)}%`;
    } else { sp.t = REST; read.textContent = "rest"; }
    B.wake();
  }

  bag.add(pointer(stage, {
    move: (q) => { over = unproj(C, q[0], q[1], PT); retarget(); },
    leave: () => { over = null; retarget(); },
  }));
  bag.add(() => svg.replaceChildren());

  return {
    set: (v) => { M = machine(v); drawn = ""; if (over) retarget(); B.wake(); },
    destroy: bag.dispose,
  };
}

hairline({
  name: "dragknife",
  means: "A vinyl cutter's blade trails its holder round a design, swinging at each corner; the line cut so far follows the pointer.",
  rules: [1, 3, 5, 8],
  range: [4, 7, 11],
  tour: [[150, 150], [250, 150], [220, 205], null],
  mount,
});
