// Bird of paper: a page lifts out of the book, folds itself small and opens as a bird.
const CORNERS = [[280, 601], [379, 488], [487, 406], [545, 332], [600, 280], [659, 274], [709, 304], [765, 320], [702, 355], [686, 418], [654, 539],
  [549, 615], [533, 635], [516, 749], [498, 635], [477, 620], [422, 620], [558, 544], [616, 425], [541, 508], [442, 540], [355, 562]];
// The bird cut into triangles, and for each the edge it hangs on, so it can open fold after fold.
const folds = (() => {
  const side = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  const left = CORNERS.map((_, i) => i), cut = [];
  for (let tries = 0; left.length > 3 && tries < 400; tries++) {
    for (let i = 0; i < left.length; i++) {
      const three = [left[(i + left.length - 1) % left.length], left[i], left[(i + 1) % left.length]], [a, b, c] = three.map(k => CORNERS[k]);
      if (side(a, b, c) <= 0) continue;
      if (left.some(k => !three.includes(k) && side(a, b, CORNERS[k]) >= 0 && side(b, c, CORNERS[k]) >= 0 && side(c, a, CORNERS[k]) >= 0)) continue;
      cut.push(three);
      left.splice(i, 1);
      break;
    }
  }
  cut.push([...left]);
  const area = f => Math.abs(side(...f.map(k => CORNERS[k]))), start = cut.reduce((best, f, i) => area(f) > area(cut[best]) ? i : best, 0);
  const all = [{ corners: cut[start], hinge: null, from: -1, deep: 0 }], waiting = cut.filter((_, i) => i !== start);
  for (let i = 0; i < all.length; i++) {
    for (let n = waiting.length; n--;) {
      const hinge = waiting[n].filter(k => all[i].corners.includes(k));
      if (hinge.length === 2) all.push({ corners: waiting.splice(n, 1)[0], hinge, from: i, deep: all[i].deep + 1 });
    }
  }
  return all;
})();
const deepest = max(...folds.map(f => f.deep));
const MIDDLE = folds[0].corners.reduce((sum, k) => [sum[0] + CORNERS[k][0] / 3, sum[1] + CORNERS[k][1] / 3], [0, 0]);
// Turns a point about the line from a to b.
const about = (p, a, b, angle) => {
  const k = unit(add3(b, a, -1)), v = add3(p, a, -1), c = cos(angle), s = sin(angle), x = cross(k, v), d = (k[0] * v[0] + k[1] * v[1] + k[2] * v[2]) * (1 - c);
  return [0, 1, 2].map(i => a[i] + v[i] * c + x[i] * s + k[i] * d);
};
const spun = ([x, y, z], turn, tip, roll) => {
  [x, z] = [x * cos(turn) + z * sin(turn), z * cos(turn) - x * sin(turn)];
  [y, z] = [y * cos(tip) - z * sin(tip), z * cos(tip) + y * sin(tip)];
  return [x * cos(roll) - y * sin(roll), x * sin(roll) + y * cos(roll), z];
};
// The sheet is seen from its edge here, so the bird can take its place.
const SWAP = .706;
const SCENE = {
  id: 'paper',
  inks: `else if (which == ${TRIANGLE}) {
    // In dots: along the longest side and up from it. kind has its length, the height and where the top stands.
    vec2 at = vec2(mix(-1.5, kind.y + 1.5, (t + 1.) * .5), mix(-1.5, kind.z + 1.5, s)), low = vec2(kind.w, kind.z), high = vec2(kind.w - kind.y, kind.z);
    float left = (at.x * low.y - at.y * low.x) / max(length(low), .01), right = (at.y * high.x - (at.x - kind.y) * high.y) / max(length(high), .01);
    float inside = min(at.y, min(left, right)), cover = clamp(inside + 1.1, 0., 1.);
    // A fold catches the light along its edge.
    float fold = exp(-max(0., inside) * .45) * (kind.x - 8.);
    ink = vec4(min(tint.rgb * (.95 + .09 * s) + fold, 1.), 1.) * cover * shown;
  }`,
  pose: t => ({ shown: seg(t, 1.1, 1.13), reveal: 1, climb: seg(t, 1.1, 1.44), light: .8 * bump(t, 1.3, .14),
    dip: t < 1.12 ? 0 : Math.exp(-(t - 1.12) * 8) * sin((t - 1.12) * 17) * .05 * (1 - seg(t, 1.38, END)) }),
  book: t => ({ light: mix(.7, 1, smooth(seg(t, .2, .9))) + .4 * bump(t, .2, .1) + .35 * bump(t, 1.26, .13), gust: .2 * bump(t, .16, .08) + .1 * bump(t, 1.02, .08),
    turning: [{ along: seg(t, .02, .34), shown: .6 }] }),
  lamp: t => ({ glow: mix(.35, 1, smooth(seg(t, .1, 1))), heart: mix(.5, 1, smooth(seg(t, .05, .9))) + .3 * bump(t, .2, .1), rays: smooth(seg(t, .45, 1.1)),
    reach: mix(.5, 1, out(seg(t, .4, 1.3))), flash: bump(t, 1.31, .12), motes: seg(t, 1.05, END) }),
  between(stage, t, show) {
    if (t < .1 || t > 1.46) return;
    const { palette } = stage, lift = out(seg(t, .1, .56)), pieces = [];
    const turn = mix(-1.5, 0, lift) + PI * 2 * inOut(seg(t, .5, 1.02)), tip = mix(1.25, 0, lift) + .16 * sin(t * 7) * (1 - seg(t, .85, 1.05)),
      roll = mix(-.5, 0, lift) + .1 * sin(t * 6) * (1 - seg(t, .8, 1));
    const down = inOut(seg(t, .74, 1.12)), away = 1500;
    const draw = (corners, light, x, y, scale) => {
      const [a, b, c] = corners.map(p => { const q = spun(p, turn, tip, roll), near = away / (away - q[2]); return [x + q[0] * near * scale,
        y + q[1] * near * scale, q[2]]; });
      const across = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], other = [c[0] - a[0], c[1] - a[1], c[2] - a[2]], face = unit(cross(across, other));
      // Lit from the book below and a little from above, on whichever side is turned to the reader.
      const to = face[2] < 0 ? -1 : 1, bright = within(.42 + .5 * Math.abs(face[2]) + .28 * face[1] * to - .22 * face[0] * to) * light;
      pieces.push({ at: [a, b, c], z: (a[2] + b[2] + c[2]) / 3, bright, warm: within(face[1] * to) * .5 });
    };
    if (t < SWAP) {
      // The page, a sheet of two halves that folds twice.
      const first = PI * inOut(seg(t, .34, .54)), second = PI * inOut(seg(t, .5, .69)), a = [-46, -60, 0], b = [46, -60, 0], c = [46, 60, 0],
        d = [-46, 60, 0], o = [0, 0, 0];
      const grow = mix(.3, 1, out(seg(t, .1, .34))), x = HALF + mix(34, 0, lift), y = mix(PERCH - 22, 206, lift);
      const over = p => about(p, o, d, second), half = about(b, a, c, first);
      for (const part of [[o, d, c], [over(a), d, o], [o, c, half], [over(a), o, over(half)]]) draw(part, 1, x, y, grow * mix(1, .8, seg(t, .55, SWAP)));
    } else {
      const placed = [];
      for (const [i, fold] of folds.entries()) {
        const start = .72 + .3 * (fold.deep - 1) / deepest, angle = i ? PI * .985 * (1 - inOut(seg(t, start, start + .2))) * (fold.deep % 2 ? 1 : -1) : 0;
        const own = {};
        for (const k of fold.corners) own[k] = [CORNERS[k][0], CORNERS[k][1], 0];
        placed[i] = p => {
          let q = p;
          if (i) q = placed[fold.from](about(q, [...CORNERS[fold.hinge[0]], 0], [...CORNERS[fold.hinge[1]], 0], angle));
          return q;
        };
        const at = fold.corners.map(k => add3(placed[i](own[k]), [MIDDLE[0], MIDDLE[1], 0], -1)), [mx, my] = onStage(...MIDDLE);
        draw(at, .86 + .14 * Math.abs(sin(i * 2.39 + .6)), mix(HALF, mx, down), mix(206, my, down) - 34 * sin(PI * down), LOGO * mix(.92, 1, down));
      }
    }
    const shown = 1 - smooth(seg(t, 1.3, 1.46)), flat = seg(t, .95, 1.2);
    pieces.sort((a, b) => a.z - b.z);
    for (const { at, bright, warm } of pieces) {
      const colour = palette.paper[0].map((v, i) => mix(mix(v, palette.paper[1][i], bright), palette.warm[i], warm * (palette.dark ? .55 : .3)));
      stage.triangle(...at, colour, shown * seg(t, .1, .16), (palette.dark ? .1 : .16) * (1 - flat * .8));
    }
  },
  front(stage, t, show) {
    show.dust(t, .14, .45, 0);
    if (t > 1.1) show.dust(t, 1.1, .9, 3);
  },
};
