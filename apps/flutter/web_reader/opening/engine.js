'use strict';
// The bird, the book, their light and their movement, drawn in a worker so the app's start can't hold them up.
// tool/openings.py puts this file, letters.js and one scene together, so the page fetches a single script.
const HALF = 196.5, PERCH = 374, LOGO = .385, END = 1.5, CALM = 3.4;
const within = (v, low = 0, high = 1) => v < low ? low : v > high ? high : v;
const mix = (a, b, t) => a + (b - a) * t;
const seg = (t, from, to) => within((t - from) / (to - from));
const out = t => 1 - (1 - t) ** 3;
const inOut = t => t < .5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2;
const smooth = t => t * t * (3 - 2 * t);
const spring = (t, swing, calm) => t <= 0 ? 0 : 1 - Math.exp(-calm * t) * Math.cos(swing * t);
const bump = (t, at, wide) => Math.exp(-(((t - at) / wide) ** 2));
const steady = seed => () => (seed = seed * 16807 % 2147483647) / 2147483647;
const { sin, cos, PI, max, min, hypot } = Math;
// Passes through [time, value] pairs, resting at each, the way a wing does at the top and bottom of a beat.
const through = keys => t => {
  let i = 1;
  while (i < keys.length - 1 && t > keys[i][0]) i++;
  return mix(keys[i - 1][1], keys[i][1], smooth(seg(t, keys[i - 1][0], keys[i][0])));
};
const onStage = (x, y) => [HALF + (x - 516) * LOGO, PERCH + (y - 774) * LOGO];
const rgb = hex => [hex >> 16 & 255, hex >> 8 & 255, hex & 255].map(v => v / 255);

const NIGHT = {
  dark: true, glow: 0xf6b250, heart: 0xffd682, flash: 0xffdea0, ray: 0xffce78, letter: 0xffe3a0, halo: 0xffb446,
  hot: 0xffffff, hotHalo: 0xffe2a0, star: 0xffecc4, warm: 0xffb84a, lid: 0xfbfafb, wing: [0xc4c4cc, 0xffffff],
  farWing: [0x77767f, 0xb4b3bb], bird: [[0, '#f7f6f7'], [.34, '#fff'], [.56, '#e7e6e8'], [.73, '#f0eff0'], [.93, '#d9d8db'], [1, '#f8f7f7']],
  glowShare: .34, flashShare: .5, rayShare: .95, moteShare: .85,
  gull: 0xfff6e2, tip: 0xffe2a0, gold: 0xffd36b, goldEnd: 0xfff6dc, sun: [0xfff3c4, 0xffc95c, 0xe08a2c], paper: [0xbdbcc4, 0xffffff],
};
const DAY = {
  dark: false, glow: 0xffc454, heart: 0xffb838, flash: 0xffd278, ray: 0xffb232, letter: 0xa86a12, halo: 0,
  hot: 0x1c1c1e, hotHalo: 0, star: 0xb07016, warm: 0xffc04a, lid: 0x1f1f22, wing: [0x1c1c1e, 0x4a4a52],
  farWing: [0x5a5a62, 0x86868e], bird: [[0, '#2b2b30'], [.45, '#1c1c1e'], [1, '#121214']],
  glowShare: .5, flashShare: .4, rayShare: .6, moteShare: 1,
  gull: 0x26262a, tip: 0xffba3c, gold: 0xcf8a30, goldEnd: 0xa86a12, sun: [0xfff0bd, 0xffcb60, 0xf2a33a], paper: [0x5a5a62, 0x1c1c1e],
};
for (const palette of [NIGHT, DAY]) {
  for (const [name, value] of Object.entries(palette)) {
    if (typeof value === 'number' && value > 1) palette[name] = rgb(value);
    if (typeof value[0] === 'number') palette[name] = value.map(rgb);
  }
}

const BIRD = 'M280 601C325 503 429 462 487 406C538 356 553 301 600 280C643 259 679 278 709 304C713 308 743 314 765 320' +
  'C704 332 685 369 686 418C691 509 641 583 549 615C540 618 537 621 533 635C524 671 520 708 516 749' +
  'C510 708 507 671 498 635C494 623 489 620 477 620L422 620C531 576 611 526 616 425C582 505 509 529 442 540' +
  'C381 549 325 568 280 601Z';
const EYE = 'M646 320C646 300 676 300 676 320C676 341 646 341 646 320Z';
const SKIN = { x: 264, y: 256, wide: 512, tall: 512 };
const GOLD = ['#cc8730', '#f4b449', '#fff29d', '#ffd36b', '#e7aa43', '#f5c362', '#ecb04a', '#fff199', '#ffce62', '#d39034'];
const GOLD_AT = [0, .13, .23, .35, .48, .56, .67, .8, .91, 1];
// Each page as two curves from the spine to its outer corner: its far edge, then its near one.
const PAGES = {
  left: [[516, 748, 426, 605, 223, 611, 151, 728], [516, 774, 469, 686, 285, 662, 151, 728]],
  right: [[516, 748, 586, 613, 790, 599, 871, 727], [516, 774, 567, 685, 740, 663, 871, 727]],
};

const LETTER = 0, GLOW = 1, FEATHER = 2, STAR = 3, DISC = 4, LINE = 5, RAYS = 6, BODY = 7;
const SPRITE_VERTEX = `#version 300 es
in vec2 q; in vec4 a, b, c, d;
uniform vec3 view; uniform vec2 size;
out vec2 at; flat out vec4 tint, kind;
void main() {
  vec2 p = a.xy + a.zw * q.x + b.xy * q.y + b.zw * q.x * q.x;
  gl_Position = vec4((p * view.x + view.yz) / size * vec2(2, -2) + vec2(-1, 1), 0, 1);
  at = q; tint = c; kind = d;
}`;
// A scene can add shading of its own under these numbers, in `inks`.
const TRIANGLE = 8, ART = 9, SUN = 10, GULL = 11, NIB = 12;
// A bird far away: two wings and hardly a body. kind.y is the beat, from -1 to 1.
const GULL_INK = `else if (which == ${GULL}) {
    float w = abs(p.x), line = -kind.y * .55 * w * (1.3 - .3 * w) - .22 * sin(w * 3.1) * (1. - .5 * abs(kind.y)) + .1;
    float edge = .035 + .16 * (1. - w) * sqrt(max(0., 1. - w)) + .1 * exp(-w * w * 60.) - abs(p.y - line);
    ink = vec4(tint.rgb, 1.) * clamp(edge / max(fwidth(edge), 1e-4) + .5, 0., 1.) * step(w, .99) * shown;
  }`;
const spriteFragment = inks => `#version 300 es
precision highp float;
in vec2 at; flat in vec4 tint, kind;
uniform sampler2D letters, skin, rays, art;
uniform vec3 view; uniform vec2 size; uniform float edge[17], behind;
uniform vec3 halo, hot, hotHalo, warm, wing0, wing1;
uniform float dark, glints, aura;
out vec4 ink;
float noise() { return fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - .5; }
float ramp(float r) {
  return r < .18 ? mix(1., .8, r / .18) : r < .4 ? mix(.8, .42, (r - .18) / .22) : r < .65 ? mix(.42, .14, (r - .4) / .25)
    : r < .85 ? mix(.14, .03, (r - .65) / .2) : max(0., mix(.03, 0., (r - .85) / .15));
}
void main() {
  int which = int(kind.x + .5);
  vec2 p = vec2(at.y, at.x * 2. - 1.);
  float s = at.x, t = at.y, shown = tint.a;
  if (which == ${GLOW}) {
    float light = ramp(min(1., length(p))) * shown;
    light = max(0., light + noise() / 255. * step(.002, light));
    ink = vec4(tint.rgb * light, light * (1. - kind.y));
  } else if (which == ${LETTER}) {
    vec2 uv = (vec2(mod(kind.y, 8.), floor(kind.y / 8.)) + vec2(p.x, p.y) * .5 + .5) / vec2(8., 4.);
    float body = texture(letters, uv, kind.w).a, spread = 0.;
    vec3 colour = mix(tint.rgb, hot, kind.z);
    if (dark > .5) {
      vec2 e = vec2(.011, .022);
      spread = (textureLod(letters, uv + e * vec2(1, .4), 3.6).a + textureLod(letters, uv + e * vec2(-.4, 1), 3.6).a
        + textureLod(letters, uv + e * vec2(-1, -.4), 3.6).a + textureLod(letters, uv + e * vec2(.4, -1), 3.6).a) * aura;
      ink = vec4((mix(halo, hotHalo, kind.z) * spread * (1. - body) + colour * body) * shown, 0.);
    } else ink = vec4(colour * body, body) * shown;
  } else if (which == ${FEATHER}) {
    float side = t < 0. ? .6 : 1.;
    float wide = (.1 + .9 * smoothstep(-.02, .3, s)) * sqrt(max(0., 1. - pow(s, 7.))) * side;
    float ragged = kind.w * (sin(s * 31. + kind.y * 9.) * .05 + max(0., sin(s * 13. + kind.y * 5. + t * 2.) - .8) * .5) * smoothstep(.05, .5, abs(t));
    float edge = wide - abs(t) - ragged;
    float cover = clamp(edge / max(fwidth(edge), 1e-4) + .5, 0., 1.);
    float line = s * 34. - abs(t) * 5.;
    float barbs = sin(line * 6.283) * (1. - smoothstep(.12, .4, fwidth(line)));
    float quill = exp(-pow(t / .055, 2.)) * (1. - s * .8);
    float over = mix(.7, 1., smoothstep(-.7, .25, t)) * mix(.86, 1., smoothstep(.0, .5, s));
    vec3 colour = mix(wing0, wing1, clamp(tint.r * over + barbs * .035, 0., 1.));
    colour = colour * tint.g * mix(vec3(.86, .9, 1.06), vec3(1.), smoothstep(.7, 1., tint.g)) + (dark > .5 ? .14 : .1) * quill * tint.g;
    colour = 1. - (1. - colour) * (1. - warm * clamp(kind.z * (.75 + .5 * (1. - over)) * (.85 + .15 * barbs), 0., 1.));
    ink = vec4(min(colour, 1.), 1.) * cover * shown;
  } else if (which == ${STAR}) {
    float r = length(p);
    float light = r < .22 ? mix(1., .75, r / .22) : r < .4 ? mix(.75, .16, (r - .22) / .18) : max(0., mix(.16, 0., (r - .4) / .6));
    ink = vec4(tint.rgb, 1. - dark) * light * shown;
  } else if (which == ${DISC}) {
    float r = 1. - length(p);
    ink = vec4(tint.rgb, 1.) * clamp(r / fwidth(r) + .5, 0., 1.) * shown;
  } else if (which == ${LINE}) {
    float across = 1. - abs(t);
    ink = vec4(tint.rgb, 1. - dark) * across * across * shown * mix(kind.y, 1., s);
  } else if (which == ${RAYS}) {
    float light = texture(rays, vec2(t * .5 + .5, 1. - s)).r * shown;
    light = max(0., light + noise() / 255. * step(.002, light));
    ink = vec4(tint.rgb * light, light * (1. - dark));
  } ${inks} else {
    vec2 uv = vec2(t * .5 + .5, s);
    vec4 plain = texture(skin, uv);
    // Seen from the book: how far the light has climbed, how close it is and which edges face it.
    float near = exp(-length((uv - vec2(.49, .97)) * vec2(1., .8)) * 2.1);
    float soft = textureLod(skin, uv, 4.5).a, below = textureLod(skin, uv + vec2(.03, .075), 4.5).a;
    float facing = clamp((soft - below) * 2.4 + (1. - soft) * .35, 0., 1.);
    float climb = smoothstep(0., .3, kind.y * 1.35 - (.97 - uv.y));
    float front = exp(-pow((kind.y * 1.35 - .1 - (.97 - uv.y)) / .13, 2.)) * step(.001, kind.y) * (1. - step(.999, kind.y));
    float whole = dark > .5 && kind.w < .5 ? climb : 1.;
    vec3 lit = plain.rgb * mix(vec3(.5, .53, .62), vec3(1.), whole) * mix(tint.r, 1., whole);
    float amount = (kind.z * (near * .75 + facing * 1.1) + front * .75) * glints;
    lit = plain.a - (plain.a - lit) * (1. - warm * clamp(amount, 0., 1.));
    ink = vec4(lit, plain.a) * shown * (kind.w > .5 ? climb : 1.);
    if (kind.w > .5) ink.rgb += hotHalo * front * plain.a * .5 * shown;
  }
  if (behind > .5) {
    // Behind the book: nothing shows below its pages.
    vec2 place = (vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) - view.yz) / view.x;
    float along = min(abs(place.x - ${HALF}) / ${360 * LOGO}, .999) * 16.;
    ink *= clamp((mix(edge[int(along)], edge[int(along) + 1], fract(along)) - place.y) * view.x + .5, 0., 1.);
  }
}`;
// Where the book hides what is behind it: a line inside the thickness of its pages, from the spine outwards.
const EDGE = (() => {
  const across = ([x0, y0, x1, y1, x2, y2, x3, y3], far) => {
    let low = 0, high = 1;
    const at = (a, b, c, d, u) => { const w = 1 - u; return w * w * w * a + 3 * w * w * u * b + 3 * w * u * u * c + u * u * u * d; };
    for (let i = 0; i < 24; i++) {
      const half = (low + high) / 2;
      if (Math.abs(at(x0, x1, x2, x3, half) - 516) < far) low = half; else high = half;
    }
    return at(y0, y1, y2, y3, low);
  };
  return Array.from({ length: 17 }, (_, i) => {
    const [far, near] = [0, 1].map(n => (n ? min : max)(...['left', 'right'].map(side => across(PAGES[side][n], i * 22.5))));
    return PERCH + (far * .65 + near * .35 - 774) * LOGO;
  });
})();
const PAGE_VERTEX = `#version 300 es
in vec2 p; in vec4 e; in float f;
uniform vec3 view; uniform vec2 size;
out vec4 at; out float shown;
void main() {
  gl_Position = vec4((p * view.x + view.yz) / size * vec2(2, -2) + vec2(-1, 1), 0, 1);
  at = e; shown = f;
}`;
const PAGE_FRAGMENT = `#version 300 es
precision highp float;
in vec4 at; in float shown; uniform sampler2D gold; uniform vec3 warm; uniform float dark; out vec4 ink;
void main() {
  float cover = clamp(min(at.y, at.z - at.y) + .5, 0., 1.) * shown;
  vec3 colour = texture(gold, vec2(at.x, .5)).rgb;
  if (dark > .5 && at.w < 1.) colour *= mix(vec3(1.02, .8, .5) * at.w, vec3(1.), at.w);
  colour = 1. - (1. - colour) * (1. - warm * max(0., at.w - 1.) * .8);
  ink = vec4(colour, 1.) * cover;
}`;

class Stage {
  // Without a real graphics chip the browser gives nothing here, and the page's own picture stays: drawing this with the
  // processor would hold up the app. The canvas can be seen through until its first picture. An opaque one would be black until then.
  constructor(canvas, palette, ground) {
    this.palette = palette;
    this.ground = ground;
    this.canvas = canvas;
    const gl = this.gl = canvas.getContext('webgl2', { antialias: false, depth: false, powerPreference: 'high-performance', failIfMajorPerformanceCaveat: true });
    if (!gl) throw new Error('No WebGL 2');
    this.sprites = new Float32Array(1500 * 16);
    this.leaves = new Float32Array(16 * 46 * 7);
    this.count = this.leaf = 0;
    this.ready = new Set();
    this.sprite = this.program(SPRITE_VERTEX, spriteFragment(SCENE.inks || ''), ['q', 'a', 'b', 'c', 'd']);
    this.page = this.program(PAGE_VERTEX, PAGE_FRAGMENT, ['p', 'e', 'f']);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    const strip = [];
    for (let i = 0; i <= 6; i++) strip.push(i / 6, -1, i / 6, 1);
    this.strip = gl.createVertexArray();
    gl.bindVertexArray(this.strip);
    this.buffer(new Float32Array(strip), [[0, 2]], 0);
    this.spriteData = this.buffer(this.sprites, [[1, 4], [2, 4], [3, 4], [4, 4]], 1);
    this.sheet = gl.createVertexArray();
    gl.bindVertexArray(this.sheet);
    this.leafData = this.buffer(this.leaves, [[0, 2], [1, 4], [2, 1]], 0);
    this.drawLetters();
    this.drawGold();
    this.drawRays();
    if (SCENE.art) this.texture(4, SCENE.art(palette), true);
  }

  program(vertex, fragment, inputs) {
    const gl = this.gl, made = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(made, shader);
    }
    inputs.forEach((name, i) => gl.bindAttribLocation(made, i, name));
    gl.linkProgram(made);
    if (!gl.getProgramParameter(made, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(made) || gl.getAttachedShaders(made).map(s => gl.getShaderInfoLog(s)).join());
    }
    const places = {};
    for (let i = gl.getProgramParameter(made, gl.ACTIVE_UNIFORMS); i--;) {
      const { name } = gl.getActiveUniform(made, i);
      places[name] = gl.getUniformLocation(made, name);
    }
    return { made, places };
  }

  // Draws into a picture nobody sees, and calls back once the graphics chip has finished it.
  rehearse(draw, then) {
    const gl = this.gl, unseen = gl.createFramebuffer(), store = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, store);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, this.canvas.width, this.canvas.height);
    gl.bindFramebuffer(gl.FRAMEBUFFER, unseen);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, store);
    draw();
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    gl.flush();
    const look = () => {
      if (gl.isContextLost()) return;
      if (gl.getSyncParameter(fence, gl.SYNC_STATUS) !== gl.SIGNALED) return setTimeout(look, 4);
      gl.deleteSync(fence);
      gl.deleteFramebuffer(unseen);
      gl.deleteRenderbuffer(store);
      then();
    };
    setTimeout(look, 0);
  }

  buffer(data, parts, every) {
    const gl = this.gl, made = gl.createBuffer(), stride = parts.reduce((all, [, n]) => all + n, 0) * 4;
    gl.bindBuffer(gl.ARRAY_BUFFER, made);
    gl.bufferData(gl.ARRAY_BUFFER, data, every || parts.length > 1 ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW);
    let from = 0;
    for (const [place, n] of parts) {
      gl.enableVertexAttribArray(place);
      gl.vertexAttribPointer(place, n, gl.FLOAT, false, stride, from);
      gl.vertexAttribDivisor(place, every);
      from += n * 4;
    }
    return made;
  }

  texture(unit, picture, mips) {
    const gl = this.gl;
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mips ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    if (mips) gl.generateMipmap(gl.TEXTURE_2D);
  }

  drawLetters() {
    const sheet = new OffscreenCanvas(1024, 512), pen = sheet.getContext('2d');
    LETTERS.paths.forEach((path, i) => {
      pen.setTransform(1, 0, 0, 1, i % 8 * 128, (i >> 3) * 128);
      pen.fill(new Path2D(path));
    });
    this.texture(0, sheet, true);
  }

  drawSkin(across) {
    const side = min(1024, max(64, Math.ceil(across)));
    if (this.skinSide === side) return;
    this.skinSide = side;
    const sheet = new OffscreenCanvas(side, side), pen = sheet.getContext('2d');
    pen.scale(side / SKIN.wide, side / SKIN.tall);
    pen.translate(-SKIN.x, -SKIN.y);
    pen.fillStyle = this.shades(pen, 360, 307, 688, 642, this.palette.bird);
    pen.fill(new Path2D(BIRD + EYE), 'evenodd');
    this.texture(1, sheet, true);
  }

  shades(pen, x0, y0, x1, y1, stops) {
    const made = pen.createLinearGradient(x0, y0, x1, y1);
    for (const [at, colour] of stops) made.addColorStop(at, colour);
    return made;
  }

  drawGold() {
    const sheet = new OffscreenCanvas(512, 1), pen = sheet.getContext('2d');
    pen.fillStyle = this.shades(pen, 0, 0, 512, 0, GOLD.map((colour, i) => [GOLD_AT[i], colour]));
    pen.fillRect(0, 0, 512, 1);
    this.texture(3, sheet, false);
  }

  // The thirteen rays of the sign-in page, from the same steady numbers.
  drawRays() {
    const sheet = new OffscreenCanvas(850, 450), pen = sheet.getContext('2d'), next = steady(21);
    pen.fillStyle = '#000';
    pen.fillRect(0, 0, 850, 450);
    pen.globalCompositeOperation = 'lighter';
    pen.setTransform(.5, 0, 0, .5, 425, 450);
    for (let i = 0; i < 13; i++) {
      const angle = mix(-1.12, 1.12, (i + .5) / 13) + (next() - .5) * .12;
      const wide = .035 + next() * .07, long = 520 + next() * 360, shown = (.05 + next() * .05) * 255;
      const light = pen.createRadialGradient(0, 0, 0, 0, 0, long);
      const ray = share => `rgb(${shown * share * 2} 0 0)`;
      light.addColorStop(0, ray(1));
      light.addColorStop(20 / long, ray(1));
      light.addColorStop(mix(20 / long, 1, .55), ray(.4));
      light.addColorStop(1, ray(0));
      pen.fillStyle = light;
      for (let n = 1; n <= 6; n++) {
        const half = wide * n / 6;
        pen.beginPath();
        pen.moveTo(0, 0);
        pen.lineTo(sin(angle - half) * long, -cos(angle - half) * long);
        pen.lineTo(sin(angle + half) * long, -cos(angle + half) * long);
        pen.fill();
      }
    }
    this.texture(2, sheet, false);
  }

  resize(place, share) {
    const { gl, canvas } = this, dots = place.dots * share;
    canvas.width = Math.round(place.wide * dots);
    canvas.height = Math.round(place.tall * dots);
    gl.viewport(0, 0, canvas.width, canvas.height);
    const k = place.scale * dots;
    this.view = [k, place.x * dots - HALF * k, place.y * dots - PERCH * k];
    this.drawSkin(SKIN.wide * LOGO * place.scale * place.dots);
  }

  begin() {
    this.gl.clearColor(...this.ground, 1);
    this.gl.clear(this.gl.COLOR_BUFFER_BIT);
    this.ready.clear();
  }

  use({ made, places }) {
    const { gl, palette } = this;
    gl.useProgram(made);
    if (this.ready.has(made)) return;
    this.ready.add(made);
    gl.uniform3fv(places.view, this.view);
    gl.uniform2f(places.size, this.canvas.width, this.canvas.height);
    gl.uniform3fv(places.warm, palette.warm);
    gl.uniform1f(places.dark, palette.dark ? 1 : 0);
    if (places.gold) return gl.uniform1i(places.gold, 3);
    gl.uniform1i(places.letters, 0);
    gl.uniform1i(places.skin, 1);
    gl.uniform1i(places.rays, 2);
    if (places.art) gl.uniform1i(places.art, 4);
    gl.uniform1fv(places['edge[0]'], EDGE);
    gl.uniform1f(places.glints, palette.dark ? 1 : .38);
    for (const name of ['halo', 'hot', 'hotHalo']) gl.uniform3fv(places[name], palette[name] || [0, 0, 0]);
    this.places = places;
  }

  flush() {
    const { gl } = this;
    if (this.leaf) {
      this.use(this.page);
      gl.bindVertexArray(this.sheet);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.leafData);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.leaves, 0, this.leaf * 7);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, this.leaf);
      this.leaf = 0;
    }
    if (this.count) {
      this.use(this.sprite);
      const wing = this.wingOf || this.palette.wing;
      gl.uniform1f(this.places.aura, this.auraOf ?? .42);
      gl.uniform1f(this.places.behind, this.behind ? 1 : 0);
      gl.uniform3fv(this.places.wing0, wing[0]);
      gl.uniform3fv(this.places.wing1, wing[1]);
      gl.bindVertexArray(this.strip);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.spriteData);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.sprites, 0, this.count * 16);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 14, this.count);
      this.count = 0;
    }
  }

  add(x, y, ux, uy, vx, vy, bx, by, r, g, b, shown, kind, p1 = 0, p2 = 0, p3 = 0) {
    if (shown <= .004) return;
    if (this.leaf || this.count === 1500) this.flush();
    this.sprites.set([x, y, ux, uy, vx, vy, bx, by, r, g, b, shown, kind, p1, p2, p3], this.count++ * 16);
  }

  square(x, y, half, turn, colour, shown, kind, p1, p2, p3) {
    const c = cos(turn) * half, s = sin(turn) * half;
    this.add(x + s, y - c, -2 * s, 2 * c, c, s, 0, 0, ...colour, shown, kind, p1, p2, p3);
  }

  glow(x, y, across, down, colour, shown, plus = false) {
    this.add(x, y - down, 0, 2 * down, across, 0, 0, 0, ...colour, within(shown), GLOW, plus && this.palette.dark ? 1 : 0);
  }

  rays(turn, size, shown) {
    const x = HALF, y = PERCH - 10, wide = size * 1700 / 900 / 2, c = cos(turn), s = sin(turn);
    this.add(x, y, s * size, -c * size, c * wide, s * wide, 0, 0, ...this.palette.ray, within(shown) / 2, RAYS);
  }

  // heat turns gold ink to white, soft blurs a letter close to the eye.
  letter(which, x, y, size, turn, shown, heat = 0, soft = 0) {
    if (size > .5) this.square(x, y, size, turn, this.palette.letter, within(shown), LETTER, which, heat, soft);
  }

  star(x, y, radius, shown, colour = this.palette.star) { this.square(x, y, radius * 4, 0, colour, within(shown), STAR); }

  line(x0, y0, x1, y1, wide, colour, shown, tail = 1) {
    const dx = x1 - x0, dy = y1 - y0, long = hypot(dx, dy) || 1;
    this.add(x0, y0, dx, dy, -dy / long * wide, dx / long * wide, 0, 0, ...colour, shown, LINE, tail);
  }

  // A picture from the scene's own sheet, lying between three corners: top left, top right and bottom left.
  // cell is [x, y, wide, tall] in the sheet's eighths.
  art(cell, [x0, y0], [x1, y1], [x2, y2], light, shown) {
    this.add((x0 + x1) / 2, (y0 + y1) / 2, x2 - x0, y2 - y0, (x1 - x0) / 2, (y1 - y0) / 2, 0, 0, ...cell.slice(0, 3), within(shown), ART, cell[3], light);
  }

  // Laid on its longest side, and a dot larger all round, so no gap shows between two triangles.
  triangle(p, q, r, colour, shown, crease = 0) {
    const far = (a, b) => hypot(a[0] - b[0], a[1] - b[1]);
    if (far(p, q) > far(q, r) && far(p, q) >= far(p, r)) [p, q, r] = [r, p, q]; else if (far(p, r) > far(q, r)) [p, q, r] = [q, r, p];
    const long = far(q, r) || .01, x = (r[0] - q[0]) / long, y = (r[1] - q[1]) / long, along = (p[0] - q[0]) * x + (p[1] - q[1]) * y;
    const over = (p[1] - q[1]) * x - (p[0] - q[0]) * y, side = over < 0 ? -1 : 1, k = this.view[0], dot = 1.5 / k, up = [-y * side, x * side], tall = Math.abs(over) + 2 * dot, half = long / 2 + dot;
    this.add((q[0] + r[0]) / 2 - up[0] * dot, (q[1] + r[1]) / 2 - up[1] * dot, up[0] * tall, up[1] * tall, x * half, y * half, 0, 0,
      ...colour, within(shown), TRIANGLE + crease, long * k, Math.abs(over) * k, along * k);
  }

  // Draws behind the book: the pages hide it.
  hidden(draw) {
    this.flush();
    this.behind = true;
    draw();
    this.flush();
    this.behind = false;
  }

  // turn(u, dx, dy) places a point at u from the spine to the outer corner, so a page can bend as it rises.
  leafOf(side, turn, size, shown, light = 1) {
    if (shown <= .004) return;
    if (this.count) this.flush();
    if (this.leaf + 46 > this.leaves.length / 7) this.flush();
    const [far, near] = PAGES[side], k = this.view[0], steps = 20;
    const put = ([x, y], down, tall) => this.leaves.set([x, y, (((x - HALF) / LOGO + 365) * 720 - ((y - PERCH) / LOGO + 46) * 59) / 521881,
      down, tall, light, shown], this.leaf++ * 7);
    const joined = this.leaf > 0;
    for (let i = 0; i <= steps; i++) {
      const u = i / steps, w = 1 - u, f = [w * w * w, 3 * w * w * u, 3 * w * u * u, u * u * u];
      const at = curve => {
        const [dx, dy] = turn(u, f[0] * curve[0] + f[1] * curve[2] + f[2] * curve[4] + f[3] * curve[6] - 516,
          f[0] * curve[1] + f[1] * curve[3] + f[2] * curve[5] + f[3] * curve[7] - 774);
        return onStage(516 + dx * size, 774 + dy * size);
      };
      const a = at(far), b = at(near), dx = b[0] - a[0], dy = b[1] - a[1], long = hypot(dx, dy), tall = long * k;
      const ex = long > .01 ? dx / long / k : 0, ey = long > .01 ? dy / long / k : 1 / k;
      const top = [a[0] - ex, a[1] - ey], foot = [b[0] + ex, b[1] + ey];
      if (i === 0 && joined) { put(this.end, -1, 0); put(top, -1, tall); }
      put(top, -1, tall);
      put(foot, tall + 1, tall);
      this.end = foot;
    }
  }

  close() { this.gl.getExtension('WEBGL_lose_context')?.loseContext(); }
}

// A wing in three dimensions: arm, forearm and hand, each following the one before, with a feather for every place a
// bird has one. x is forward, y down and z towards the reader.
const add3 = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const mix3 = (a, b, t) => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
const unit = v => { const l = hypot(...v) || 1; return [v[0] / l, v[1] / l, v[2] / l]; };
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const seen = ([x, y, z]) => {
  const near = 1 + z / 1700;
  return [640 + (x - 640) * near - z * .1, 440 + (y - 440) * near + z * .36];
};
const bone = (raise, sweep, side) => [-sin(sweep), -sin(raise) * cos(sweep), cos(raise) * cos(sweep) * side];

function drawWing(stage, place, { beat, flex = 0, fold = 0, spread = 1, far = false, shown = 1, light = 0, tone = 1 }) {
  const side = far ? -1 : 1, open = 1 - fold;
  const [arm, fore, hand] = beat.map(v => mix(.35, v, open));
  const shoulder = [628, 468, 34 * side];
  const d1 = bone(arm, mix(1.25, .3, open), side), d2 = bone(fore, mix(.2, -.12 + flex * .5, open), side);
  const d3 = bone(hand, mix(1.35, .42 + flex * .75, open), side);
  const elbow = add3(shoulder, d1, mix(60, 118, open)), wrist = add3(elbow, d2, mix(50, 132, open));
  const back = unit([-1, .1 + fold * .75, 0]);
  const feather = (root, along, long, wide, tone1, bright, bend, seed) => {
    const face = unit(cross(along, back)), across = unit(cross(face, along));
    const tip = add3(root, along, long), a = seen(root), b = seen(tip), w = seen(add3(root, across, wide));
    const c = seen(add3(tip, face, bend * side)), at = place(a[0], a[1]), to = place(b[0], b[1]), broad = place(w[0], w[1]);
    const bent = place(c[0], c[1]);
    const facing = Math.abs(face[1]) * .25 + .75;
    // The book is below: a feather is warmer the lower it hangs and the more its face looks down.
    const fromBook = hypot(b[0] - 516, b[1] - 760), warmth = light * 1.5 * Math.exp(-fromBook / 300) * (.6 + .4 * Math.abs(face[1]));
    stage.add(at[0], at[1], to[0] - at[0], to[1] - at[1], broad[0] - at[0], broad[1] - at[1], bent[0] - to[0], bent[1] - to[1],
      tone1, bright * tone * facing, 0, shown, FEATHER, seed, warmth, 0);
  };
  const size = mix(.66, 1, open), springy = (beat[2] - beat[1]) * 90;
  const fan = i => mix(1.42, .1, i) * mix(.5, spread, open);
  const hands = 9, arms = 9;
  // Long feathers first, then the two rows that cover their roots.
  for (let i = hands - 1; i >= 0; i--) {
    const u = i / (hands - 1), a = fan(u), along = unit(add3([d3[0] * cos(a), d3[1] * cos(a), d3[2] * cos(a)], back, sin(a)));
    feather(add3(wrist, d3, 70 * u * size), along, mix(205, 262, sin(u * 2.4)) * size, 25 * size, mix(.62, .95, u), 1, springy * (.5 + u), i);
  }
  const armRoot = u => u < .4 ? mix3(shoulder, elbow, .25 + u * 1.875) : mix3(elbow, wrist, (u - .4) / .6);
  for (let i = arms - 1; i >= 0; i--) {
    const u = i / (arms - 1), along = unit(add3(back, d2, .1 + .16 * u * spread));
    feather(armRoot(u), along, mix(168, 205, u) * size, 26 * size, mix(.55, .72, u), 1, springy * .3 * u, i + 20);
  }
  for (const [row, long, wide, tone1] of [[8, .56, 24, .86], [9, .34, 22, 1]]) {
    for (let i = row - 1; i >= 0; i--) {
      const u = i / (row - 1), u1 = min(1, u * 1.7), u2 = max(0, (u - .588) / .412);
      const root = u2 > 0 ? add3(wrist, d3, 62 * u2 * size) : armRoot(u1);
      const a = mix(1.3, .22, u2) * mix(.5, spread, open);
      const along = u2 > 0 ? unit(add3([d3[0] * cos(a), d3[1] * cos(a), d3[2] * cos(a)], back, sin(a))) : unit(add3(back, d2, .1 + .2 * u1));
      feather(add3(root, back, -9), along, mix(180, 205, u) * long * size, wide * size, tone1, 1, 0, i + 40);
    }
  }
}

// How the book opens, the same in every scene and in the page's simple version, which the canvas takes over from.
const unfold = t => ({ angle: (1 - spring(max(0, t + .04) * 1.75, 6.2, 4.6)) * 1.34, size: mix(.72, 1, out(seg(t, 0, .5))), shown: smooth(seg(t, 0, .16)) });

const REST = { shown: 1, x: 0, y: 0, turn: 0, size: 1, wings: null, dark: 1, light: 0, climb: 1, reveal: 0 };

class Performance {
  constructor(scene, stage) {
    this.scene = scene;
    this.stage = stage;
    this.detail = this.lit = 1;
    this.joined = null;
    const next = steady(103958108), any = () => LETTERS.order[Math.floor(next() * LETTERS.order.length)];
    this.motes = [];
    for (let i = 0; i < 30; i++) {
      this.motes.push({ letter: any(), x: (i % 2 ? 1 : -1) * mix(46, 158, next()), period: 6 + next() * 5, offset: next(),
        size: 12 + next() * 13, sway: next() * 6, tall: 210 + next() * 130 });
      next();
    }
    const loose = steady(77);
    this.specks = Array.from({ length: 70 }, () => ({ angle: mix(-1.35, 1.35, loose()), far: mix(.35, 1, loose()),
      born: loose() * .22, life: mix(1.3, 3.4, loose()), size: mix(.35, 1.25, loose() ** 2), sway: loose() * 6.3 }));
    this.loose = [[-112, -172, .04, 2.9, 1.1], [118, -196, .14, 3.3, -.8], [-140, -92, .02, 2.4, 2.3], [96, -84, .2, 2.5, .2]]
      .map(([x, y, born, life, turn]) => ({ x, y, born, life, turn }));
  }

  // t is the scene's own time. From END on, every value is the one the sign-in page draws at the same clock.
  // `opened` is how long the book has been opening, which is longer than t if the scene had to wait for its script.
  paint(t, opened = t) {
    const { stage, scene } = this, { palette } = stage, clock = CALM - END + t, playing = t < END;
    const pose = { ...REST, ...(playing && scene.pose ? scene.pose(t) : null) };
    const book = playing ? { ...unfold(opened), ...scene.book?.(t) } : null;
    const lamp = { glow: 1, heart: 1, rays: 1, reach: 1, flash: 0, motes: 1, ...(playing && scene.lamp ? scene.lamp(t) : null) };
    // What still glows from the scene is gone when it ends.
    const last = 1 - smooth(seg(t, 1.36, END));
    pose.light *= last;
    lamp.flash *= last;
    // A scene that joins once the page's own bird has landed brings up its light gently.
    this.lit = this.joined === null ? 1 : smooth(seg(t, this.joined, this.joined + .7));
    stage.begin();
    this.light(clock, lamp);
    if (playing) scene.behind?.(stage, t, this);
    if (pose.behind) stage.hidden(() => this.bird(t, clock, pose));
    this.book(t, book, pose.dip || 0);
    if (playing) scene.between?.(stage, t, this);
    if (!pose.behind) this.bird(t, clock, pose);
    if (this.joined === null) scene.front?.(stage, t, this);
    if (lamp.flash > .02) stage.glow(HALF + 8, PERCH - 105, 175, 170, palette.flash, lamp.flash * palette.flashShare, true);
    stage.flush();
  }

  light(clock, lamp) {
    const { stage } = this, { palette } = stage, idle = .92 + .08 * sin(clock * 1.3);
    stage.glow(HALF, PERCH - 60, 330, 360, palette.glow, palette.glowShare * lamp.glow * idle * mix(.6, 1, this.lit));
    stage.glow(HALF, PERCH - 6, 190, 88, palette.heart, .5 * lamp.heart * idle * mix(.6, 1, this.lit) + lamp.flash * .35);
    const ray = lamp.rays * mix(1, .38, smooth(seg(clock, 2.4, 4))) * palette.rayShare * this.lit, size = 560 * lamp.reach;
    stage.rays(.05 * sin(clock * .42), size, ray);
    stage.rays(-.06 * sin(clock * .31 + 1), size, ray * .7);
    const shown = smooth(seg(clock, 1.7, 3.2)) * palette.moteShare * lamp.motes * this.lit;
    for (const m of this.motes) {
      const p = (clock / m.period + m.offset) % 1;
      stage.letter(m.letter, HALF + m.x * mix(.8, 1.05, p) + sin(clock * .7 + m.sway) * 7, PERCH - 52 - m.tall * p,
        m.size * mix(1, .72, p), sin(clock * .4 + m.sway) * .4, shown * sin(PI * p ** .55) * mix(1, .55, p));
    }
  }

  book(t, book, dip) {
    const { stage } = this, { angle = 0, size = 1, shown = 1, gust = 0, light = 1, turning = [] } = book || {};
    const tilt = lift => (u, dx, dy) => { const a = lift(u), c = cos(a), s = sin(a); return [dx * c - dy * s, dx * s + dy * c]; };
    for (const { along, shown: leafShown } of turning) {
      if (along <= 0 || along >= 1) continue;
      stage.leafOf('right', (u, dx, dy) => {
        const a = PI * inOut(within(along * 1.4 - u * .4)), up = sin(a);
        return [dx * cos(a) - dy * up * .12, dy * (1 - .25 * up) - Math.abs(dx) * up * .86];
      }, .98, leafShown * shown * min(1, sin(PI * along) * 1.6), light);
    }
    stage.leafOf('left', tilt(u => angle + dip + gust * u * u), size, shown, light);
    stage.leafOf('right', tilt(u => -angle - dip - gust * 1.12 * u * u), size, shown, light);
  }

  bird(t, clock, pose) {
    if (pose.shown <= .004) return;
    const { stage } = this, { palette } = stage, still = t >= END;
    const nod = max(0, sin(clock * .53 + 1)) ** 24 * .05, breath = 1 + .005 * sin(clock * 2.1);
    const a = pose.turn - nod * (still ? 1 : seg(t, 1.2, END)), c = cos(a) * pose.size, s = sin(a) * pose.size, dip = (pose.dip || 0) * 200;
    const wide = pose.wide ?? 1, tall = breath * (pose.tall ?? 1);
    const place = (x, y) => {
      const dx = (x - 516) * wide, dy = (y - 749) * tall;
      return onStage(516 + pose.x / LOGO + dx * c - dy * s, 749 + pose.y / LOGO + dip + dx * s + dy * c);
    };
    const wings = pose.wings, share = pose.shown;
    const winged = wings && wings.fold < 1, tone = palette.dark ? pose.dark * mix(.8, 1, smooth(seg(pose.climb, .3, .9))) : 1;
    const fading = winged ? 1 - smooth(seg(wings.fold, .5, 1)) : 0;
    if (winged) {
      stage.flush();
      stage.wingOf = palette.farWing;
      drawWing(stage, place, { ...wings, beat: wings.beat.map(v => v * .94 + .05), far: true, shown: share * fading, light: pose.light * .8, tone });
      stage.flush();
      stage.wingOf = null;
    }
    const o = place(SKIN.x + SKIN.wide / 2, SKIN.y), u = place(SKIN.x + SKIN.wide / 2, SKIN.y + SKIN.tall), v = place(SKIN.x + SKIN.wide, SKIN.y);
    stage.add(o[0], o[1], u[0] - o[0], u[1] - o[1], v[0] - o[0], v[1] - o[1], 0, 0, palette.dark ? pose.dark : 1, 0, 0, share, BODY, pose.climb, pose.light, pose.reveal);
    const blink = clock % 5.3, shut = still ? (blink < .16 ? sin(blink / .16 * PI) : 0) : pose.shut || 0;
    if (shut > .02) {
      const top = place(661, 301 + 1), foot = place(661, 301 + 38 * shut), across = place(678, 302);
      stage.add(top[0], top[1], foot[0] - top[0], foot[1] - top[1], across[0] - top[0], across[1] - top[1], 0, 0, ...palette.lid, share, DISC);
    }
    if (winged) drawWing(stage, place, { ...wings, shown: share * fading, light: pose.light, tone });
  }

  // Gold dust and a few loose feathers after the bird has touched the book at a moment `from`.
  dust(t, from, many = 1, feathers = 4) {
    const { stage } = this, { palette } = stage;
    this.specks.slice(0, Math.round(70 * many * this.detail)).forEach((p, i) => {
      const life = (t - from - p.born) / p.life;
      if (life <= 0 || life >= 1) return;
      const s = life * p.life, rush = 1 - Math.exp(-s * 3.4);
      stage.star(HALF + sin(p.angle) * 168 * p.far * rush + sin(s * 1.7 + p.sway) * 7 * rush,
        PERCH - 22 - cos(p.angle) * 210 * p.far * rush + 17 * s * s, p.size,
        sin(PI * life ** .45) * (.6 + .4 * sin(s * 9 + p.sway * 3)), i % 3 ? palette.glow : palette.star);
    });
    stage.flush();
    for (const p of this.loose.slice(0, feathers)) {
      const s = t - from - p.born, life = s / p.life;
      if (life <= 0 || life >= 1) continue;
      const swing = sin(s * 2.3 + p.turn * 2), a = p.turn + swing * .75 + s * .25;
      const x = HALF + p.x * (1 + .25 * out(within(s))) + swing * 17, y = PERCH + p.y + 46 * s + 7 * cos(s * 4.6 + p.turn * 4);
      const long = 36, wide = 4.6 * (.45 + .55 * Math.abs(cos(s * 1.7 + p.turn))), c = cos(a), n = sin(a);
      stage.add(x - c * long / 2, y - n * long / 2, c * long, n * long, -n * wide, c * wide, n * 5 * swing, -c * 5 * swing,
        .9, palette.dark ? .78 : 1, 0, .9 * smooth(seg(life, 0, .12)) * (1 - smooth(seg(life, .65, 1))), FEATHER, p.turn * 7, .4, 1);
    }
  }
}
