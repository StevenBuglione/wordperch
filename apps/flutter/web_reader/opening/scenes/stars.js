// Constellation: a night sky, a line drawn from star to star, and the figure fills with light.
const POINTS = [[280, 601], [379, 488], [487, 406], [545, 332], [600, 280], [659, 274], [709, 304], [765, 320], [702, 355], [686, 418], [654, 539],
  [549, 615], [533, 635], [516, 749], [498, 635], [477, 620], [422, 620], [558, 544], [616, 425], [541, 508], [442, 540], [355, 562]].map(p => onStage(...p));
const sky = (() => {
  const next = steady(1931);
  return Array.from({ length: 190 }, (_, i) => {
    const deep = next() ** 1.7;
    return { x: mix(-90, 483, next()), y: mix(-60, 470, next()), deep, size: mix(.28, 1.25, deep), phase: next() * 6.3, born: next() * .34, order: i / 190 };
  });
})();
const corner = (i, t) => {
  const [x, y] = POINTS[i % POINTS.length], apart = 1 - out(seg(t, .02 + i * .008, .52 + i * .014));
  return [x + sin(i * 7.3) * 84 * apart, y + cos(i * 4.7) * 70 * apart];
};
const SCENE = {
  id: 'stars',
  pose: t => ({ shown: seg(t, 1.02, 1.06), reveal: 1, climb: seg(t, 1.0, 1.42), light: .7 * bump(t, 1.25, .16) }),
  book: t => ({
    light: mix(.55, 1, smooth(seg(t, .8, 1.3))) + .45 * bump(t, 1.24, .14),
  }),
  lamp: t => ({ glow: mix(.3, 1, smooth(seg(t, .8, 1.35))), heart: mix(.45, 1, smooth(seg(t, .8, 1.35))), rays: smooth(seg(t, 1.0, 1.45)),
    reach: mix(.5, 1, out(seg(t, 1, END))), flash: .9 * bump(t, 1.28, .13), motes: seg(t, 1.1, END) }),
  behind(stage, t, show) {
    const night = 1 - smooth(seg(t, 1.12, END));
    for (const s of sky) {
      if (s.order > show.detail) continue;
      const slide = (1 - out(seg(t, 0, 1.4))) * (14 + 46 * s.deep);
      stage.star(s.x + slide, s.y - slide * .35, s.size, seg(t, s.born, s.born + .16) * (.5 + .42 * sin(t * 5 + s.phase)) * mix(.5, 1, s.deep) * night);
    }
    const fall = seg(t, .3, .62);
    if (fall > 0 && fall < 1) {
      const e = out(fall), x = mix(352, 62, e), y = mix(22, 168, e), long = 118 * sin(PI * fall), shown = sin(PI * fall ** .7);
      stage.line(x + long * .894, y - long * .447, x, y, 1.5, stage.palette.star, shown, 0);
      stage.star(x, y, 1.9, shown);
    }
  },
  front(stage, t, show) {
    if (t >= END) return;
    const { palette } = stage, count = POINTS.length, drawn = inOut(seg(t, .36, 1.08)) * count, fade = 1 - smooth(seg(t, 1.16, 1.4));
    for (let i = 0; i < count && i < drawn; i++) {
      const a = corner(i, t), b = corner(i + 1, t), share = within(drawn - i), x = mix(a[0], b[0], share), y = mix(a[1], b[1], share);
      const fresh = Math.exp(-max(0, drawn - i - 1) * .55);
      stage.line(a[0], a[1], x, y, 3.4, palette.glow, .34 * fade * (.35 + fresh));
      stage.line(a[0], a[1], x, y, .95, palette.star, (.62 + .38 * fresh) * fade);
      if (share < 1) stage.star(x, y, 3, fade);
    }
    for (let i = 0; i < count; i++) {
      const [x, y] = corner(i, t), met = bump(drawn, i, .9);
      stage.star(x, y, 1.45 + met * 1.7, seg(t, .02 + i * .008, .16 + i * .01) * (.85 + .15 * sin(t * 8 + i)) * fade);
    }
    const [x, y] = onStage(661, 320);
    stage.star(x, y, 1.8, seg(t, .9, 1) * fade);
  },
};
