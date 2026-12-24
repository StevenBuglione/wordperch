// First light: the sun rises out of the book behind the bird, far birds cross it, and the light passes into the feathers.
const early = (() => { const next = steady(615); return Array.from({ length: 9 }, (_, i) => ({ x: next() * 46 + (i % 2 ? 1 : -1) * i * 7,
  y: next() * 34 + i * 3.4, size: 4.2 + next() * 3.4, quick: 11 + next() * 4, beat: next() * 6.3 })); })();
const SCENE = {
  id: 'light',
  inks: GULL_INK + `else if (which == ${SUN}) {
    float r = length(p), rim = kind.y > .01 ? smoothstep(0., kind.y, 1. - r) : clamp((1. - r) / max(fwidth(r), 1e-5) + .5, 0., 1.);
    vec3 disc = r < .55 ? mix(vec3(1.), wing1, r / .55) : mix(wing1, wing0, (r - .55) / .45);
    disc = mix(tint.rgb, disc, smoothstep(0., .5, r));
    // Haze lies in bands over the lower half.
    float low = smoothstep(-.1, 1., s * 2. - 1.), bands = .5 + .5 * sin((s * 2. - 1.) * (s * 2. - 1.) * 34. - kind.z);
    float cover = 1. - low * smoothstep(.62, .8, bands) * .62;
    ink = vec4(disc, 1.) * rim * cover * shown;
  }`,
  pose: t => ({ shown: smooth(seg(t, .04, .14)), dark: mix(.05, 1, smooth(seg(t, .95, 1.4))), climb: seg(t, .9, 1.4), light: .4 * smooth(seg(t, .5,
    .95)) * (1 - smooth(seg(t, 1.12, END))) }),
  book: t => ({ light: mix(.5, 1, smooth(seg(t, .15, .9))) + .35 * bump(t, .62, .2) + .2 * bump(t, 1.2, .14), gust: .05 * bump(t, .4, .14) }),
  lamp: t => ({ glow: mix(.25, 1, smooth(seg(t, .1, .9))) + .25 * bump(t, .8, .25), heart: mix(.4, 1, smooth(seg(t, .05, .7))), rays: smooth(seg(t,
    .35, 1.0)), reach: mix(.4, 1, out(seg(t, .3, 1.2))),
    flash: .55 * bump(t, 1.2, .16), motes: seg(t, .95, END) }),
  behind(stage, t, show) {
    const { palette } = stage, leaving = smooth(seg(t, .94, 1.38)), rise = out(seg(t, .1, .95)), shown = (1 - leaving) ** 1.8 * seg(t, .06, .16);
    if (shown <= 0) return;
    const y = PERCH + mix(118, -96, rise), size = 112 * mix(1, 1.3, leaving);
    stage.glow(HALF, y, size * 2.3, size * 2.3, palette.glow, .5 * shown * rise, true);
    stage.hidden(() => {
      stage.wingOf = [palette.sun[2], palette.sun[1]];
      stage.square(HALF, y, size, 0, palette.sun[0], shown, SUN, .9 * leaving, t * 5);
      stage.flush();
      stage.wingOf = null;
      const along = seg(t, .3, 1.2), dusk = palette.dark ? [.09, .05, .02] : palette.gull;
      for (const g of early) stage.square(mix(330, 82, along) + g.x, mix(206, 172, along) + g.y - 14 * sin(PI * along), g.size, -.1, dusk, .9 * seg(t,
        .3, .42) * (1 - seg(t, 1.0, 1.2)), GULL, sin(t * g.quick + g.beat));
    });
  },
  front: (stage, t, show) => show.dust(t, .9, .8, 2),
};
