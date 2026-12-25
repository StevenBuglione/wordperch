// One line: a pen of light writes the whole bird without being lifted.
const written = (() => {
  const all = 'M-420 640C-260 980 60 1010 190 880C300 770 200 660 90 740C-10 815 90 930 250 860C420 780 250 690 280 601' + BIRD.slice(BIRD.indexOf('C'), -1);
  const pairs = [], points = [];
  let from;
  for (const [, kind, text] of all.matchAll(/([MCL])([^MCL]*)/g)) {
    const n = text.match(/-?[\d.]+/g).map(Number);
    if (kind === 'M') from = n;
    else if (kind === 'L') { pairs.push([from, from, n, n]); from = n; }
    else for (let i = 0; i < n.length; i += 6) { pairs.push([from, n.slice(i, i + 2), n.slice(i + 2, i + 4), n.slice(i + 4, i + 6)]); from = n.slice(i + 4, i + 6); }
  }
  let long = 0, last = null;
  pairs.forEach((curve, which) => {
    for (let i = last ? 1 : 0; i <= 40; i++) {
      const u = i / 40, w = 1 - u, at = k => w * w * w * curve[0][k] + 3 * w * w * u * curve[1][k] + 3 * w * u * u * curve[2][k] + u * u * u * curve[3][k];
      const p = onStage(at(0), at(1));
      if (last) long += hypot(p[0] - last[0], p[1] - last[1]);
      points.push([...p, long, which]);
      last = p;
    }
  });
  // As many steps of the same length.
  let i = 0;
  const even = at => {
    while (i < points.length - 2 && points[i + 1][2] < at) i++;
    const a = points[i], b = points[i + 1], share = within((at - a[2]) / (b[2] - a[2] || 1));
    return [mix(a[0], b[0], share), mix(a[1], b[1], share)];
  };
  const count = 440;
  return { long, count, at: Array.from({ length: count + 1 }, (_, n) => even(long * n / count)), figure: points.find(p => p[3] === 4)[2] / long };
})();
const onLine = share => {
  const at = within(share) * written.count, i = min(written.count - 1, Math.floor(at)), a = written.at[i], b = written.at[i + 1];
  return [mix(a[0], b[0], at - i), mix(a[1], b[1], at - i)];
};
const penAt = t => seg(t, .06, 1.06) ** 1.12;
const SCENE = {
  id: 'line',
  // A broad pen held at one angle: thick and thin come from the direction of the stroke.
  inks: `else if (which == ${NIB}) {
    float side = 1. - abs(t), edge = clamp(side / max(fwidth(t), 1e-4), 0., 1.);
    vec3 gold = mix(tint.rgb * mix(.72, 1., smoothstep(-.9, .5, t)), hot, kind.y * (dark > .5 ? 1. : .0));
    gold += (dark > .5 ? .35 : .25) * exp(-pow((t - .25) / .3, 2.)) * (1. - kind.y);
    ink = vec4(min(gold, 1.), 1.) * edge * shown;
  }`,
  pose: t => ({ shown: seg(t, 1.02, 1.05), reveal: 1, climb: seg(t, 1.02, 1.42), light: .8 * bump(t, 1.26, .16) }),
  book: t => ({ light: mix(.6, 1, smooth(seg(t, .3, 1.1))) + .5 * bump(t, .9, .1) + .35 * bump(t, 1.24, .14), gust: .1 * bump(t, .36, .1) }),
  lamp: t => ({ glow: mix(.3, 1, smooth(seg(t, .3, 1.2))), heart: mix(.45, 1, smooth(seg(t, .2, 1.1))) + .3 * bump(t, .9, .1), rays: smooth(seg(t, .85, 1.4)),
    reach: mix(.5, 1, out(seg(t, .85, END))), flash: bump(t, 1.27, .13), motes: seg(t, 1.05, END) }),
  between(stage, t, show) {
    const { palette } = stage, head = penAt(t), tail = smooth(seg(t, .62, 1.08)) * written.figure, fade = 1 - smooth(seg(t, 1.2, 1.44)), { count, at } = written;
    if (head <= 0 || fade <= 0) return;
    const from = Math.floor(tail * count), to = min(count, Math.ceil(head * count));
    for (const glowing of [true, false]) {
      for (let i = from; i < to; i++) {
        const a = at[i], share = min(1, head * count - i), b = [mix(a[0], at[i + 1][0], share), mix(a[1], at[i + 1][1], share)];
        const dx = b[0] - a[0], dy = b[1] - a[1], long = hypot(dx, dy) || 1, fresh = Math.exp(-(head - i / count) * 13) * (1 - seg(t, 1.06, 1.3));
        const thin = smooth(seg(i / count, tail, tail + .05)) * (tail > 0 ? 1 : smooth(seg(i / count, 0, .08)));
        if (glowing) stage.line(a[0], a[1], b[0], b[1], 5 + 6 * fresh, palette.glow, (.12 + .34 * fresh) * fade * thin);
        else {
          const nx = -dy / long, ny = dx / long, over = .35 / long, side = nx * .766 + ny * -.643 < 0 ? -1 : 1, broad = mix(.35, 1, thin);
          stage.add(a[0] - dx * over, a[1] - dy * over, dx * (1 + 2 * over), dy * (1 + 2 * over), (nx * .85 + .766 * 1.15 * side) * broad,
            (ny * .85 - .643 * 1.15 * side) * broad, 0, 0,
            ...palette.gold.map((v, k) => mix(v, palette.goldEnd[k], seg(i / count, written.figure, 1))), fade * min(1, thin * 3), NIB, fresh);
        }
      }
      if (glowing && palette.dark) stage.flush();
    }
  },
  front(stage, t, show) {
    const { palette } = stage, head = penAt(t), leaving = 1 - smooth(seg(t, 1.04, 1.16)), [x, y] = onLine(head);
    if (head > 0 && leaving > 0) {
      const shown = leaving * seg(t, .06, .12);
      stage.glow(x, y, 34, 34, palette.tip, .75 * shown, true);
      stage.star(x, y, 3.4, shown, palette.dark ? palette.hot : palette.tip);
      stage.star(x, y, 1.6, shown);
      // Sparks and letters fall from the pen.
      for (let i = 0; i < 54 * show.detail; i++) {
        const age = (t * 1.9 + i * .618) % 1, born = t - age / 1.9;
        if (born < .08 || born > 1.05) continue;
        const [bx, by] = onLine(penAt(born)), away = i * 2.4, go = out(age);
        if (i % 3) stage.star(bx + sin(away) * 24 * go, by + cos(away) * 17 * go + 40 * age * age, mix(1.25, .4, age) * (.6 + .4 * sin(i * 7)),
          1 - age, i % 2 ? palette.glow : palette.star);
        else stage.letter(LETTERS.order[i % LETTERS.order.length], bx + sin(away) * 22 * go, by + cos(away) * 15 * go + 30 * age * age,
          7 + 3 * sin(i), sin(i) * age * 2.4, .85 * (1 - age), .4 * (1 - age));
      }
    }
    show.dust(t, 1.18, .6, 2);
  },
};
