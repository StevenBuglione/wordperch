// The page sends a canvas and later the moment to play from. After that nothing here waits for the page.
const now = () => performance.timeOrigin + performance.now();
const DETAIL = [[1, 1], [.8, .7], [.6, .45], [.45, .3]];
let show, place, began, t = 0, last = 0, rate = 1, step = 0, usual = 1 / 60, late = 0, frames = 0, asked = 0, closed = false;
const log = [];
const next = self.requestAnimationFrame ? run => requestAnimationFrame(run) : run => setTimeout(() => run(performance.now()), 16);

function lighter() {
  if (step === DETAIL.length - 1) return false;
  const [share, detail] = DETAIL[++step];
  show.stage.resize(place, share);
  show.detail = detail;
  late = frames = 0;
  return true;
}

function frame(at) {
  if (closed) return;
  asked = next(frame);
  const passed = last ? (at - last) / 1000 : 0, opened = (now() - began) / 1000;
  last = at;
  if (passed > 0) {
    log.push(passed);
    usual = min(max(1 / 125, passed), mix(usual, 1 / 60, .02));
    frames++;
    if (passed > usual * 1.6) late++;
    if (frames >= 24) {
      if (late > 4) lighter();
      late = frames = 0;
    }
  }
  t += min(passed, .1) * (t < END ? rate : 1);
  try {
    show.paint(t, max(t, opened));
  } catch (problem) {
    stop(String(problem));
  }
}

function stop(problem) {
  if (closed) return;
  closed = true;
  if (asked && self.cancelAnimationFrame) cancelAnimationFrame(asked);
  show?.stage.close();
  postMessage({ closed: true, problem, step, frames: log });
  self.close();
}

self.onmessage = ({ data }) => {
  if (data.canvas) {
    ({ place, began } = data);
    data.canvas.addEventListener?.('webglcontextlost', () => stop('context lost'));
    try {
      const stage = new Stage(data.canvas, data.dark ? NIGHT : DAY, data.ground);
      stage.resize(place, 1);
      show = new Performance(SCENE, stage);
      // Say so once the graphics chip has really drawn the scene, out of sight.
      stage.rehearse(() => { for (const moment of [.2, .8, 1.35, END]) show.paint(moment); }, () => postMessage({ ready: true }));
    } catch (problem) {
      return stop(String(problem));
    }
  } else if (data.from !== undefined) {
    t = data.from;
    if (t >= END) show.joined = t;
    frame(performance.now());
  } else if (data.place) {
    place = data.place;
    show?.stage.resize(place, DETAIL[step][0]);
  } else if (data.within !== undefined) {
    rate = max(1, (END - t) / max(.05, data.within));
  } else if (data.stop) stop();
};
