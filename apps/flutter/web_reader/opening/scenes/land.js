// Coming home, in first light: out of the dark on heavy wings, down onto the book, and the light climbs the feathers.
const LANDS = .94;
const raise = through([[-.02, 1.05], [.15, -.62], [.31, 1.0], [.47, -.6], [.64, 1.2], [.8, -.12], [.93, 1.02], [1.12, .5], [1.4, .3]]);
const path = t => {
  const u = seg(t, 0, LANDS), e = 1 - (1 - u) ** 1.75, m = 1 - e;
  const bob = -9 * raise(t - .05) * (1 - smooth(seg(t, .62, LANDS)));
  return [m * m * m * -262 + 3 * m * m * e * -186 + 3 * m * e * e * -62,
    m * m * m * -196 + 3 * m * m * e * -62 + 3 * m * e * e * -84 + bob, e];
};
const settle = t => t < LANDS ? 0 : Math.exp(-(t - LANDS) * 7.5) * sin((t - LANDS) * 17) * .075 * (1 - seg(t, 1.36, END));
const SCENE = {
  id: 'land',
  pose(t) {
    const [x, y, e] = path(t), braking = bump(t, .74, .15);
    return {
      shown: smooth(seg(t, .02, .2)), x, y, size: mix(.52, 1, smooth(e)), dip: settle(t),
      turn: mix(.22, 0, smooth(seg(t, .1, .55))) - .42 * braking + .05 * bump(t, 1.03, .06),
      dark: mix(.2, 1, smooth(seg(t, .12, .98))), climb: seg(t, .92, 1.42),
      light: .85 * smooth(seg(t, .35, .95)) * (1 - smooth(seg(t, 1.1, END))),
      wings: { beat: [raise(t), raise(t - .035), raise(t - .075)], flex: max(0, raise(t) - raise(t - .04)) * 1.6,
        spread: mix(.86, 1.25, braking), fold: smooth(seg(t, .99, 1.36)) },
    };
  },
  book: t => ({
    gust: .3 * bump(t, .84, .08) + .16 * bump(t, .98, .07) + .05 * sin((t - .9) * 21) * bump(t, 1.12, .12),
    light: mix(.55, 1, seg(t, .1, .6)) + .35 * bump(t, .99, .13),
    turning: [0, 1, 2, 3, 4].map(i => ({ along: seg(t, .7 + i * .055, 1.12 + i * .06), shown: .62 })),
  }),
  lamp: t => ({ glow: mix(.3, 1, smooth(seg(t, .1, 1.1))), heart: mix(.45, 1, smooth(seg(t, .05, 1))), reach: mix(.45, 1, out(seg(t, .5, 1.3))),
    rays: smooth(seg(t, .55, 1.15)), flash: bump(t, 1.0, .15), motes: seg(t, .8, END) }),
  front: (stage, t, show) => show.dust(t, LANDS - .02),
};
