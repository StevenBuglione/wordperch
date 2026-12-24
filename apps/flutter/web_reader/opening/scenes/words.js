// Words take flight: a book's letters lift off its pages, circle, and become the bird.
const swarm = (() => {
  const next = steady(7), shape = new Path2D(BIRD + EYE), pen = new OffscreenCanvas(1, 1).getContext('2d'), all = [];
  const any = () => LETTERS.order[Math.floor(next() * LETTERS.order.length)];
  for (let gy = 268; gy < 750; gy += 10.5) {
    for (let gx = 276; gx < 768; gx += 10.5) {
      const x = gx + (next() - .5) * 8, y = gy + (next() - .5) * 8;
      if (!pen.isPointInPath(shape, x, y, 'evenodd')) continue;
      all.push({ letter: any(), born: .1 + next() * .36, angle: next() * 6.283, speed: 3.6 + next() * 2.6, reach: 56 + next() * 118,
        tall: 90 + next() * 176, home: onStage(x, y), arrives: .98 + seg(y, 749, 270) * .26 + next() * .08, size: 7.5 + next() * 11,
        turn: (next() - .5) * 6, order: next() });
    }
  }
  return all;
})();
const near = (() => {
  const next = steady(41);
  return Array.from({ length: 9 }, () => ({ letter: LETTERS.order[Math.floor(next() * 80)], x: (next() - .5) * 380, born: .14 + next() * .4,
    size: 60 + next() * 70, turn: (next() - .5) * 3, speed: 620 + next() * 380 }));
})();
const SCENE = {
  id: 'words',
  fly(stage, t, front, detail) {
    stage.flush();
    stage.auraOf = .13;
    for (const p of swarm) {
      const life = t - p.born;
      if (life <= 0 || p.order > detail) continue;
      const angle = p.angle + p.speed * life, close = cos(angle), home = inOut(seg(t, p.arrives - .44, p.arrives));
      if (front !== (close >= 0 || home > .5)) continue;
      const up = out(within(life / .7)), wide = p.reach * mix(.12, 1, smooth(within(life / .45)));
      const gone = 1 - smooth(seg(t, p.arrives + .06, p.arrives + .2));
      stage.letter(p.letter, mix(HALF + sin(angle) * wide, p.home[0], home), mix(PERCH - 14 - p.tall * up - 40 * life, p.home[1], home),
        mix(p.size * (1 + .4 * close), 4.9, home), p.turn * (1 - home) * life, within(life * 9) * mix(.42 + .42 * close, .9, home) * gone,
        smooth(seg(home, .55, .95)), max(0, close - .55) * 3 * (1 - home));
    }
  },
  pose: t => ({ shown: seg(t, 1.0, 1.04), reveal: 1, climb: seg(t, 1.0, 1.4), light: .8 * bump(t, 1.24, .16),
    dip: t < 1.2 ? 0 : Math.exp(-(t - 1.2) * 8) * sin((t - 1.2) * 17) * .03 * (1 - seg(t, 1.4, END)) }),
  book: t => ({
    gust: .12 * bump(t, .42, .14), light: 1 + .5 * bump(t, .4, .22),
    turning: [0, 1, 2, 3, 4, 5].map(i => ({ along: seg(t, .1 + i * .06, .44 + i * .065), shown: .6 })),
  }),
  lamp: t => ({ glow: mix(.3, 1, smooth(seg(t, .1, .8))), heart: mix(.45, 1, smooth(seg(t, .05, .6))) + .25 * bump(t, .4, .22), reach: mix(.5, 1, out(seg(t, .1, .9))),
    rays: smooth(seg(t, .16, .8)), flash: bump(t, 1.26, .13), motes: seg(t, 1, END) }),
  between: (stage, t, show) => SCENE.fly(stage, t, false, show.detail),
  front(stage, t, show) {
    if (t < END) {
      SCENE.fly(stage, t, true, show.detail);
      stage.flush();
      stage.auraOf = null;
      for (const b of near) {
        const life = t - b.born;
        if (life > 0 && life < .95) stage.letter(b.letter, HALF + b.x * (1 + life), PERCH + 50 - b.speed * life, b.size, b.turn * life, .24 * sin(PI * life / .95), 0, 3.4);
      }
    }
    show.dust(t, 1.2, .5, 2);
  },
};
