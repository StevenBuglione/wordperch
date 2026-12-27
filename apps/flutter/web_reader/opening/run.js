// The page sends a canvas and later the moment to play from. After that nothing here waits for the page.
const now = () => performance.timeOrigin + performance.now();
// The milliseconds a graphics chip may take for the four pictures of the rehearsal, and what it took.
const SLOW = 40, drawn = [];
const DETAIL = [[1, 1], [.8, .7], [.6, .45], [.45, .3]];
let show, place, began, t = 0, last = 0, rate = 1, step = 0, usual = 1 / 60, late = 0, frames = 0, asked = 0, closed = false;
// Frames the graphics chip hasn't finished, when it last finished one and the longest it left the picture standing.
const pending = [];
let shown = 0, still = 0, first = null, leaving = false;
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
  const { gl } = show.stage;
  while (pending.length && gl.getSyncParameter(pending[0], gl.SYNC_STATUS) === gl.SIGNALED) {
    gl.deleteSync(pending.shift());
    if (shown) {
      if (!leaving) still = max(still, (at - shown) / 1000);
      log.push((at - shown) / 1000);
    } else first = (now() - began) / 1000;
    shown = at;
  }
  // Drawing more would only make the queue longer, for the app as well. The scene waits and goes on from here.
  if (pending.length > 1) return;
  const passed = last ? (at - last) / 1000 : 0, opened = (now() - began) / 1000;
  last = at;
  if (passed > 0) {
    usual = min(1 / 60, mix(usual, max(1 / 125, passed), .1));
    frames++;
    if (passed > max(usual * 1.6, 1 / 45)) late++;
    if (frames >= 24) {
      if (late > 4) lighter();
      late = frames = 0;
    }
  }
  t += min(passed, 1 / 30) * (t < END ? rate : 1);
  try {
    show.paint(t, max(t, opened));
    pending.push(gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0));
    gl.flush();
  } catch (problem) {
    stop(String(problem));
  }
}

// The picture may be standing still at this very moment.
function standing() {
  if (shown && !leaving) still = max(still, (performance.now() - shown) / 1000);
}

function stop(problem) {
  if (closed) return;
  closed = true;
  if (asked && self.cancelAnimationFrame) cancelAnimationFrame(asked);
  show?.stage.close();
  standing();
  postMessage({ closed: true, problem, step, first, still: shown ? still : null, drawn, frames: log });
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
      // Say so once the graphics chip has really drawn the scene, out of sight. A chip that is slow twice in a row would
      // take the time from the app's own start, so it gets no scene and the page's own bird lands. Once says nothing: the
      // first pictures may have waited for the scene's shaders or for the app.
      const rehearse = then => {
        const begun = performance.now();
        stage.rehearse(() => { for (const moment of [.2, .8, 1.35, END]) show.paint(moment); }, () => {
          if (closed) return;
          drawn.push(Math.round(performance.now() - begun));
          then(drawn.at(-1) > SLOW);
        });
      };
      const ready = () => postMessage({ ready: true });
      rehearse(slow => slow ? rehearse(still => still ? stop('slow') : ready()) : ready());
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
  } else if (data.leaving) {
    // From here on the browser may be preparing what the app draws first. That says nothing about the scene.
    standing();
    leaving = true;
  } else if (data.stop) stop();
};
