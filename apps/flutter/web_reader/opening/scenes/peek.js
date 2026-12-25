// Peekaboo: something moves behind the book. A head comes up, looks one way and the other, ducks, and the bird is out.
const LEAP = 1.0, DOWN = 1.24;
const beatOf = through([[.96, -.2], [1.03, 1.1], [1.1, -.55], [1.17, 1.0], [1.25, .3], [1.4, .25]]);
const SCENE = {
  id: 'peek',
  pose(t) {
    const up = spring(t - .3, 13, 7.5), jump = seg(t, LEAP, DOWN), look = smooth(seg(t, .54, .64)) - smooth(seg(t, .74, .84));
    const duck = sin(PI * seg(t, .88, 1.05)), ears = smooth(seg(t, .3, .36));
    return {
      shown: t < .3 ? 0 : ears, behind: jump < .5, wide: cos(look * PI), tall: 1 + .1 * sin(PI * seg(t, .97,
        1.12)) - (t < DOWN ? 0 : Math.exp(-(t - DOWN) * 9) * sin((t - DOWN) * 21) * .1 * (1 - seg(t, 1.42, END))),
      y: mix(mix(205, 104, up) + duck * 26, 0, inOut(jump)) - sin(PI * jump) * 66, turn: (.07 * sin(t * 13) * up - .12 * look * sin(PI * seg(t, .5,
        .86))) * (1 - jump) - .16 * sin(PI * jump),
      shut: sin(PI * seg(t, .47, .55)) + sin(PI * seg(t, .67, .73)), dark: mix(.62, 1, smooth(seg(t, .95, 1.2))), light: .5 * smooth(seg(t, .3,
        .5)) * (1 - smooth(seg(t, 1.25, END))) + .4 * bump(t, 1.26, .1),
      wings: t < LEAP - .02 ? null : { beat: [beatOf(t), beatOf(t - .03), beatOf(t - .06)], flex: .2, spread: 1.05, fold: 1 - smooth(seg(t,
        LEAP - .02, LEAP + .05)) * (1 - smooth(seg(t, 1.24, 1.42))) },
    };
  },
  book: t => ({
    dip: .1 * bump(t, .13, .035) + .13 * bump(t, .24, .035) - .06 * bump(t, .98,
      .05) + (t < DOWN ? 0 : Math.exp(-(t - DOWN) * 8) * sin((t - DOWN) * 18) * .085 * (1 - seg(t, 1.4, END))),
    gust: .1 * bump(t, .32, .05) + .22 * bump(t, 1.08, .07), light: mix(.65, 1, smooth(seg(t, .1, .9))) + .3 * bump(t, .32, .08) + .35 * bump(t, DOWN + .02, .1),
    turning: [0, 1].map(i => ({ along: seg(t, .98 + i * .05, 1.34 + i * .06), shown: .6 })),
  }),
  lamp: t => ({ glow: mix(.35, 1, smooth(seg(t, .15, 1.1))) + .2 * bump(t, .34, .1), heart: mix(.5, 1, smooth(seg(t, .1, .9))) + .2 * bump(t, .24,
    .05), rays: smooth(seg(t, .95, 1.35)),
    reach: mix(.5, 1, out(seg(t, .95, 1.45))), flash: .35 * bump(t, .34, .07) + bump(t, DOWN + .03, .1), motes: seg(t, 1.0, END) }),
  front(stage, t, show) {
    // The letters it knocks out of the pages.
    if (t > .3 && t < 1.1) {
      for (let i = 0; i < 18; i++) {
        const life = (t - .3 - (i % 5) * .018) / (.5 + (i % 4) * .07), angle = (i / 17 - .5) * 2.5;
        if (life <= 0 || life >= 1) continue;
        const s = life * .6, x = HALF + sin(angle) * (48 + 210 * s), y = PERCH - 48 - cos(angle) * 230 * s + 330 * s * s;
        stage.letter(LETTERS.order[i * 3], x, y, 8 + 3 * sin(i * 2), i + life * 3 * sin(i), 1 - life ** 2, .5 * (1 - life));
      }
    }
    show.dust(t, .3, .35, 0);
    if (t > DOWN - .02) show.dust(t, DOWN - .02, 1, 4);
  },
};
