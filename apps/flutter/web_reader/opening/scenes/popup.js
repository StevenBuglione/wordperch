// Pop-up book: hills, pines, clouds and a sun stand up from the pages, the bird springs up, and the land folds away.
const UNIT = 96;
// The cut-outs lie on one sheet, each in its own place: [x, y, wide, tall] in eighths of the sheet.
const CUT = { sun: [0, 0, 4, 4], hills: [0, 4, 8, 2.6], cloud: [4, 0, 2, 1.2], pine: [6, 0, 1.4, 2.4], near: [4, 1.6, 1.4, 2.4], ridge: [0, 6.7, 8, 1.3] };
const shade = (pen, y0, y1, a, b) => { const made = pen.createLinearGradient(0, y0, 0, y1); made.addColorStop(0, a); made.addColorStop(1, b); return made; };
const picture = palette => {
  const sheet = new OffscreenCanvas(8 * UNIT, 8 * UNIT), pen = sheet.getContext('2d'), night = palette.dark;
  const on = ([x, y], draw) => { pen.save(); pen.translate(x * UNIT, y * UNIT); draw(); pen.restore(); };
  // Every cut-out has a thin bright edge, as thick paper has.
  const edge = night ? '#ffe7b3' : '#fffaf0';
  const cut = (path, fill, wide = 2) => { pen.fillStyle = fill; pen.fill(path); pen.save(); pen.clip(path); pen.strokeStyle = edge;
    pen.globalAlpha = .55; pen.lineWidth = wide * 2; pen.stroke(path); pen.restore(); };
  on(CUT.sun, () => {
    const disc = new Path2D(), light = pen.createRadialGradient(192, 178, 10, 192, 192, 184);
    disc.arc(192, 192, 180, 0, 7);
    light.addColorStop(0, night ? '#fff3c4' : '#fff0bd'); light.addColorStop(.6, night ? '#ffc95c' : '#ffcb60'); light.addColorStop(1, night ? '#e08a2c' : '#f2a33a');
    cut(disc, light, 3);
  });
  on(CUT.hills, () => {
    const back = new Path2D('M4 250C90 60 200 40 300 128C380 10 500 -6 590 112C660 40 730 60 764 250Z'),
      front = new Path2D('M4 250C120 130 250 150 340 214C450 110 620 120 764 250Z');
    cut(back, shade(pen, 20, 250, night ? '#a86c26' : '#fbe9c2', night ? '#4a2c0e' : '#eec274'));
    cut(front, shade(pen, 120, 250, night ? '#7d4d19' : '#f3cd86', night ? '#3a220a' : '#e2a94e'));
  });
  on(CUT.ridge, () => cut(new Path2D('M4 125C150 30 300 90 384 118C480 80 640 30 764 125Z'), shade(pen, 30, 125, night ? '#c98631' : '#dd9f45',
    night ? '#5d3812' : '#c07f27')));
  on(CUT.cloud, () => {
    const cloud = new Path2D('M22 104C-2 104 -2 68 26 66C24 30 74 18 90 44C112 22 150 38 146 66C182 58 190 104 164 104Z');
    cut(cloud, shade(pen, 20, 104, night ? '#fffaf0' : '#ffeec8', night ? '#cfc2a8' : '#e3c78c'));
  });
  for (const [cell, a, b] of [[CUT.pine, night ? '#a86f28' : '#e8b45c', night ? '#5d3812' : '#c9882f'], [CUT.near, night ? '#e0a044' : '#d08f35',
    night ? '#8a5418' : '#9c6217']]) {
    on(cell, () => {
      cut(new Path2D('M60 200H74V228H60Z'), b, 1);
      for (const [y, half] of [[92, 62], [44, 50], [2, 36]]) cut(new Path2D(`M67 ${y}L${67 + half} ${y + 112}Q67 ${y + 98} ${67 - half} ${y + 112}Z`),
        shade(pen, y, y + 112, a, b), 1.6);
    });
  }
  return sheet;
};
// [cut-out, middle, foot above the spine line, wide, up at, down at, how far away]. The furthest first.
const LAND = [['sun', 0, 74, 150, .12, 1.0, 0], ['hills', 0, 5, 246, .18, 1.07, .1], ['cloud', -88, 118, 58, .28, 1.02, .2], ['cloud', 86, 150, 48, .33, 1.05, .2],
  ['pine', -92, 6, 50, .3, 1.02, .4], ['pine', 100, 6, 56, .34, 1.04, .4], ['ridge', 0, 6, 240, .26, 1.0, .5], ['near', -66, 4, 42, .4, .98, .8],
    ['near', 76, 4, 46, .43, 1.0, .8], ['near', -106, 2, 34, .46, .99, .8]];
const bounce = t => spring(t, 13, 6.4);
const SCENE = {
  id: 'popup',
  art: picture,
  inks: `else if (which == ${ART}) {
    vec4 plain = texture(art, (tint.rg + vec2((t * .5 + .5) * tint.b, s * kind.y)) / 8.);
    // Lying down it is in shadow; the foot stays darker, where it meets the page.
    ink = vec4(plain.rgb * kind.z * mix(1., .72, smoothstep(.6, 1., s)), plain.a) * shown;
  }`,
  pose(t) {
    const up = spring(t - .5, 13, 8.5);
    return { shown: seg(t, .5, .54), tall: max(.02, up), turn: (1 - up) * .42, dark: mix(.45, 1, smooth(seg(t, .5, .8))), light: .7 * bump(t, .78,
      .16) + .45 * bump(t, 1.2, .14) };
  },
  book: t => ({ light: mix(.7, 1, smooth(seg(t, .1, .6))) + .35 * bump(t, .5, .1) + .3 * bump(t, 1.28, .1), gust: .12 * bump(t, .12,
    .05) + .1 * bump(t, .5, .06) - .05 * bump(t, 1.3, .07) }),
  lamp: t => ({ glow: mix(.45, 1, smooth(seg(t, .1, .8))), heart: mix(.5, 1, smooth(seg(t, .05, .6))), rays: smooth(seg(t, 1.0, 1.45)),
    reach: mix(.55, 1, out(seg(t, .95, END))),
    flash: .7 * bump(t, .56, .1) + .5 * bump(t, 1.3, .1), motes: seg(t, 1.0, END) }),
  behind(stage, t) {
    stage.hidden(() => {
      for (const [name, x, foot, wide, from, until, far] of LAND) {
        if (t < from) continue;
        // The sun sinks behind the book, everything else folds down.
        const sun = name === 'sun', up = sun ? spring(t - from, 8, 7.5) : bounce(t - from), down = inOut(seg(t, until, until + .34)), stands = sun ? up : up * (1 - down);
        if (stands < .01) continue;
        const cell = CUT[name], tall = wide * cell[3] / cell[2] * stands, lean = (1 - min(1, stands)) * 26 * (x < 0 ? -1 : 1),
          drift = name === 'cloud' ? 5 * sin(t * 2 + x) : 0;
        // The land slides a little as the reader leans closer.
        const middle = HALF + x * mix(.8, 1, min(1, up)) + drift, y = PERCH - 7 - foot * stands + (sun ? 236 * down : 0), across = wide / 2 * mix(.9, 1, min(1, stands));
        if (sun && stage.palette.dark) stage.glow(middle, y - tall / 2, 165, 165 * min(1, stands), stage.palette.glow, .42 * min(1, stands) * (1 - down));
        stage.art(cell, [middle - across + lean, y - tall], [middle + across + lean, y - tall], [middle - across, y],
          mix(sun ? .85 : stage.palette.dark ? .4 : .82, 1, within(stands)) * (1 + .08 * far), seg(t, from,
          from + .05) * (1 - (name === 'cloud' ? smooth(seg(down, .1, .6)) : seg(down, .8, 1))));
      }
    });
  },
  front(stage, t, show) {
    show.dust(t, .46, .8, 0);
    if (t > 1.24) show.dust(t, 1.24, .5, 3);
  },
};
