// Murmuration: a flock pours in from far away, folds over itself like smoke and settles into one bird.
const flock = (() => {
  const next = steady(4021), shape = new Path2D(BIRD + EYE), pen = new OffscreenCanvas(1, 1).getContext('2d'), all = [];
  for (let gy = 268; gy < 750; gy += 11.5) {
    for (let gx = 276; gx < 768; gx += 11.5) {
      const x = gx + (next() - .5) * 8, y = gy + (next() - .5) * 8;
      if (!pen.isPointInPath(shape, x, y, 'evenodd')) continue;
      const far = Math.cbrt(next()), up = next() * 2 - 1, round = Math.sqrt(1 - up * up);
      all.push({ home: onStage(x, y), arrives: 1.0 + seg(y, 749, 270) * .22 + next() * .07, lag: next() ** 1.4 * .2, angle: next() * 6.283,
        round: far * round, up: far * up, beat: next() * 6.283, quick: 21 + next() * 9, order: next() });
    }
  }
  return all;
})();
const TRAIL = [[372, 96], [250, 10], [-48, 150], [208, 236]];
const flying = (p, t) => {
  const s = t - p.lag * smooth(seg(t, 0, .5)), u = within(s / .98), w = 1 - u,
    at = i => w * w * w * TRAIL[0][i] + 3 * w * w * u * TRAIL[1][i] + 3 * w * u * u * TRAIL[2][i] + u * u * u * TRAIL[3][i];
  const angle = p.angle + s * 4.6, breath = 1 + .38 * sin(s * 6.5 + p.angle), close = mix(.3, 1, smooth(seg(s, -.1, .5))) * (1 - .3 * seg(s, .7, 1));
  const x = cos(angle) * p.round * 112 * breath * close, z = sin(angle) * p.round, y = p.up * 66 * close * (1 + .3 * cos(s * 5 + p.round * 4)) + z * 22;
  // The whole cloud leans into its turn.
  const lean = .75 * sin(s * 4.2 + .6), near = 1 + z * .3;
  // The last value is how fast it goes sideways, for the way it leans.
  const [from, first, second, to] = TRAIL.map(point => point[0]);
  const speed = 3 * (w * w * (first - from) + 2 * w * u * (second - first) + u * u * (to - second)) - sin(angle) * p.round * 515 * close;
  return [at(0) + (x * cos(lean) - y * sin(lean)) * near, at(1) + (x * sin(lean) + y * cos(lean)) * near, z, speed];
};
const SCENE = {
  id: 'flock',
  inks: GULL_INK,
  pose: t => ({ shown: seg(t, 1.02, 1.06), reveal: 1, climb: seg(t, 1.02, 1.42), light: .8 * bump(t, 1.26, .16),
    dip: t < 1.2 ? 0 : Math.exp(-(t - 1.2) * 8) * sin((t - 1.2) * 17) * .03 * (1 - seg(t, 1.4, END)) }),
  book: t => ({ light: mix(.7, 1, smooth(seg(t, .3, 1))) + .4 * bump(t, 1.2, .18), gust: .1 * bump(t, .74, .12) + .07 * bump(t, 1.02, .1),
    turning: [0, 1].map(i => ({ along: seg(t, .56 + i * .08, .98 + i * .09), shown: .6 })) }),
  lamp: t => ({ glow: mix(.35, 1, smooth(seg(t, .2, 1.1))), heart: mix(.45, 1, smooth(seg(t, .3, 1.1))), reach: mix(.5, 1, out(seg(t, .5, 1.3))),
    rays: smooth(seg(t, .6, 1.2)), flash: bump(t, 1.28, .13), motes: seg(t, 1, END) }),
  between(stage, t, show) {
    const { palette } = stage, colour = [0, 0, 0];
    // Those behind are drawn first.
    const near = [];
    const draw = (p, [fx, fy, z, speed]) => {
      const home = inOut(seg(t, p.arrives - .46, p.arrives)), close = .5 + .5 * z;
      const x = mix(fx, p.home[0], home), y = mix(fy, p.home[1], home), gone = 1 - smooth(seg(t, p.arrives + .06, p.arrives + .2));
      const warm = (palette.dark ? .75 : .38) * Math.exp(-hypot(x - HALF, (y - PERCH + 20) * .8) / 105);
      for (let i = 0; i < 3; i++) colour[i] = mix(palette.gull[i], palette.glow[i], warm);
      const size = mix(mix(3.6, 11.5, close * close) * mix(.42, 1, smooth(seg(t, 0, .5))), 4.4, home);
      const shown = mix(mix(.34, 1, close), .95, home) * gone * smooth(seg(t, .02 + p.order * .1, .16 + p.order * .16));
      stage.square(x, y, size, max(-.7, min(.7, speed * .0007)) * (1 - home), colour, shown, GULL, sin(t * p.quick + p.beat) * mix(1, .35, home));
    };
    for (const p of flock) {
      if (p.order > show.detail) continue;
      const at = flying(p, t);
      if (at[2] > 0) near.push([p, at]); else draw(p, at);
    }
    for (const [p, at] of near) draw(p, at);
  },
  front: (stage, t, show) => show.dust(t, 1.2, .6, 3),
};
