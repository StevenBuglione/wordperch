import 'symbol_pen.dart';

void drawClose(SymbolPen pen) => pen
  ..line(6.3, 6.3, 17.7, 17.7)
  ..line(17.7, 6.3, 6.3, 17.7);

void drawMore(SymbolPen pen) {
  for (final x in const [5.5, 12.0, 18.5]) {
    pen.line(x - .01, 12, x + .01, 12, weight: 1.81);
  }
}

const ribbon = <Corner>[
  (6.6, 3.7, 2.8),
  (17.4, 3.7, 2.8),
  (17.4, 20.5, .9),
  (12, 16, .9),
  (6.6, 20.5, .9),
];

void drawBookmark(SymbolPen pen) => pen.shape(ribbon);

void drawBookmarkFilled(SymbolPen pen) =>
    pen.shape(ribbon, ink: SymbolInk.solid);

void drawFocus(SymbolPen pen) => pen
  ..line(7.2, 5.6, 16.8, 5.6)
  ..line(5.6, 12, 18.4, 12, weight: 2.54)
  ..line(7.2, 18.4, 16.8, 18.4);

void drawListen(SymbolPen pen) => pen
  ..trace('M3.8 15V12.2A8.2 8.2 0 0 1 20.2 12.2V15')
  ..line(5.1, 15.1, 5.1, 18.1, weight: 2.42)
  ..line(18.9, 15.1, 18.9, 18.1, weight: 2.42);

void drawPage(SymbolPen pen) => pen
  ..trace(
    'M12 7.1C10.2 5.5 7.5 4.8 4.6 4.8Q2.9 4.8 2.9 6.5V15.9Q2.9 17.5 4.5 17.5'
    'C7.5 17.5 10.2 18.1 12 19.7',
  )
  ..trace(
    'M12 7.1C13.8 5.5 16.5 4.8 19.4 4.8Q21.1 4.8 21.1 6.5V15.9'
    'Q21.1 17.5 19.5 17.5C16.5 17.5 13.8 18.1 12 19.7',
  )
  ..line(12, 7.1, 12, 19.7);

void drawContents(SymbolPen pen) {
  for (final y in const [6.0, 12.0, 18.0]) {
    pen
      ..dot(4.5, y, 1.2)
      ..line(9, y, 20.3, y);
  }
}

void drawFind(SymbolPen pen) => pen
  ..ring(10.5, 10.5, 6.7)
  ..line(15.4, 15.4, 20.3, 20.3);

void drawTextSize(SymbolPen pen) => pen
  ..shape(const [(1.9, 18.4, 0), (6.9, 5.4, .5), (11.9, 18.4, 0)], open: true)
  ..line(3.6, 14, 10.2, 14)
  ..ring(18, 14.8, 3.6)
  ..line(21.6, 11.2, 21.6, 18.4);

void drawAsk(SymbolPen pen) => pen.trace(
  'M12 3.7C17.1 3.7 21 7.1 21 11.4C21 15.7 17.1 19.1 12 19.1'
  'C11 19.1 10 19 9.1 18.7C7.9 19.7 6.4 20.4 4.8 20.5'
  'C4.3 20.5 4.1 20 4.4 19.6C5 18.7 5.4 17.8 5.5 16.8'
  'C3.9 15.4 3 13.5 3 11.4C3 7.1 6.9 3.7 12 3.7Z',
);

void drawTalk(SymbolPen pen) => pen
  ..line(3.8, 10.2, 3.8, 13.8)
  ..line(7.9, 7, 7.9, 17)
  ..line(12, 3.9, 12, 20.1)
  ..line(16.1, 8, 16.1, 16)
  ..line(20.2, 10.2, 20.2, 13.8);

void drawXray(SymbolPen pen) {
  for (final (sx, sy) in const [(1, 1), (-1, 1), (1, -1), (-1, -1)]) {
    double x(double at) => 12 - sx * at;
    double y(double at) => 12 - sy * at;
    pen.shape([
      (x(8.6), y(4.4), 0),
      (x(8.6), y(8.6), 3),
      (x(4.4), y(8.6), 0),
    ], open: true);
  }
  pen
    ..dot(12, 9.5, 2.5)
    ..trace(
      'M7.4 16.1C7.4 14.3 9.4 13.2 12 13.2S16.6 14.3 16.6 16.1'
      'Q16.6 17 15.7 17H8.3Q7.4 17 7.4 16.1Z',
      ink: SymbolInk.flat,
    );
}

void drawNotebook(SymbolPen pen) => pen
  ..box(4.8, 3.2, 19.2, 20.8, 3)
  ..line(8.8, 3.2, 8.8, 20.8)
  ..line(12.6, 8, 15.6, 8)
  ..line(12.6, 11.8, 15.6, 11.8);

void drawHighlights(SymbolPen pen) => pen
  ..turned(
    42,
    12,
    11,
    () => pen
      ..shape(const [
        (8.6, 1, 1.4),
        (15.4, 1, 1.4),
        (15.4, 10.6, 1.4),
        (13.9, 13.6, .8),
        (13.9, 17.4, .5),
        (10.1, 19.4, .5),
        (10.1, 13.6, .8),
        (8.6, 10.6, 1.4),
      ])
      ..line(10.1, 13.6, 13.9, 13.6),
  )
  ..line(12.6, 20.7, 20.4, 20.7);

void drawMusic(SymbolPen pen) => pen
  ..turned(
    -22,
    6.4,
    17.8,
    () => pen.trace(
      'M3.3 17.8a3.1 2.45 0 1 0 6.2 0a3.1 2.45 0 1 0-6.2 0',
      ink: SymbolInk.flat,
    ),
  )
  ..turned(
    -22,
    16.6,
    15.7,
    () => pen.trace(
      'M13.5 15.7a3.1 2.45 0 1 0 6.2 0a3.1 2.45 0 1 0-6.2 0',
      ink: SymbolInk.flat,
    ),
  )
  ..line(8.6, 17, 8.6, 6.2)
  ..line(18.8, 14.9, 18.8, 4.1)
  ..shape(const [
    (8.6, 5.9, .6),
    (18.8, 3.8, .6),
    (18.8, 6.4, .3),
    (8.6, 8.5, .3),
  ], ink: SymbolInk.solid);

void drawAbout(SymbolPen pen) => pen
  ..trace(
    'M5 18.5V6Q5 3.2 7.8 3.2H17.2Q19 3.2 19 5V16.2H7.3A2.3 2.3 0 0 0 7.3 20.8H19',
  )
  ..line(9.4, 7.8, 14.6, 7.8);

void drawBackToPlace(SymbolPen pen) => pen
  ..shape(const [(8.6, 4.6, 0), (4.1, 9.1, .4), (8.6, 13.6, 0)], open: true)
  ..trace('M4.4 9.1H14.6A5.1 5.1 0 0 1 14.6 19.3H9.6');

const playHalves = <List<Corner>>[
  [(7.6, 4.4, 1.3), (13.9, 8.2, 0), (13.9, 15.8, 0), (7.6, 19.6, 1.3)],
  [(13.9, 8.2, 0), (19.6, 11.6, .7), (19.6, 12.4, .7), (13.9, 15.8, 0)],
];

const pauseHalves = <List<Corner>>[
  [(6.4, 5, 1), (8.9, 5, 1), (8.9, 19, 1), (6.4, 19, 1)],
  [(15.1, 5, 1), (17.6, 5, 1), (17.6, 19, 1), (15.1, 19, 1)],
];

void _halves(SymbolPen pen, List<List<Corner>> halves) {
  for (final half in halves) {
    pen.shape(half, ink: SymbolInk.solid);
  }
}

void drawPlay(SymbolPen pen) => _halves(pen, playHalves);
void drawPause(SymbolPen pen) => _halves(pen, pauseHalves);

void drawForward(SymbolPen pen) => pen
  ..shape(const [
    (2.9, 6.7, 1),
    (10.8, 12, 1),
    (2.9, 17.3, 1),
  ], ink: SymbolInk.solid)
  ..shape(const [
    (13.1, 6.7, 1),
    (21, 12, 1),
    (13.1, 17.3, 1),
  ], ink: SymbolInk.solid);

const _five =
    'M15.7 10.1H12.9L12.6 12.9C13 12.6 13.6 12.4 14.1 12.4'
    'A1.8 1.8 0 0 1 14.1 16C13.3 16 12.7 15.7 12.3 15.1';

void drawAhead15(SymbolPen pen) => _fifteen(pen, 1);
void drawBack15(SymbolPen pen) => _fifteen(pen, -1);

void _fifteen(SymbolPen pen, int way) {
  double x(double at) => 12 + way * at;
  pen
    ..arc(12, 12.9, 8.3, way > 0 ? -34 : -90, 304)
    ..shape([
      (x(-2.2), 1.9, 0),
      (x(.5), 4.6, .3),
      (x(-2.2), 7.3, 0),
    ], open: true)
    ..shape(
      const [(8.5, 11.2, 0), (10, 10.1, .3), (10, 16, 0)],
      open: true,
      weight: .8,
    )
    ..add(decodeVector([_five]), weight: .8);
}

void drawSentenceBack(SymbolPen pen) => _sentence(pen, 1);
void drawSentenceAhead(SymbolPen pen) => _sentence(pen, -1);

void _sentence(SymbolPen pen, int way) {
  double x(double at) => 12 - way * at;
  pen
    ..line(x(8), 6, x(-8), 6)
    ..line(x(7.6), 15.2, x(-8), 15.2)
    ..shape([
      (x(3.9), 11.1, 0),
      (x(8), 15.2, .3),
      (x(3.9), 19.3, 0),
    ], open: true);
}

void drawSpeed(SymbolPen pen) => pen
  ..arc(12, 13.4, 8.7, 148, 244)
  ..line(12, 13.4, 15.9, 9.2)
  ..dot(12, 13.4, 1.7);

const moon =
    'M10.2 4.4A8.3 8.3 0 1 0 19.8 14.6A.55 .55 0 0 0 19 13.9'
    'A6.9 6.9 0 0 1 10.9 5.1A.55 .55 0 0 0 10.2 4.4Z';

void drawDark(SymbolPen pen) => pen.trace(moon);

void drawSleepTimer(SymbolPen pen) => pen
  ..trace(
    'M8.6 6.6A7.3 7.3 0 1 0 17.4 15.8A.55 .55 0 0 0 16.7 15.1'
    'A6.1 6.1 0 0 1 9.3 7.4A.55 .55 0 0 0 8.6 6.6Z',
  )
  ..shape(
    const [(15.6, 3.8, 0), (20.6, 3.8, .3), (15.6, 9.6, .3), (20.6, 9.6, 0)],
    open: true,
    weight: .92,
  );

void drawBookmarks(SymbolPen pen) => pen
  ..shape(const [
    (4, 7, 2.4),
    (14, 7, 2.4),
    (14, 21, .8),
    (9, 17.2, .8),
    (4, 21, .8),
  ])
  ..trace('M8.4 3H16Q19.6 3 19.6 6.6V17.4');

void drawBookmarkAdd(SymbolPen pen) => pen
  ..shape(ribbon)
  ..line(12, 7.2, 12, 12.4)
  ..line(9.4, 9.8, 14.6, 9.8);

void drawRewind(SymbolPen pen) =>
    pen.turned(180, 12, 12, () => drawForward(pen));

void drawSkipAhead(SymbolPen pen) => pen
  ..shape(const [
    (5, 5.6, 1.4),
    (15.4, 12, 1.4),
    (5, 18.4, 1.4),
  ], ink: SymbolInk.solid)
  ..line(18.9, 5.8, 18.9, 18.2);

void drawSkipBack(SymbolPen pen) =>
    pen.turned(180, 12, 12, () => drawSkipAhead(pen));

void drawAskUnread(SymbolPen pen) {
  drawAsk(pen);
  pen.dot(12, 11.4, 2.2);
}

void drawAskRead(SymbolPen pen) {
  drawAsk(pen);
  pen.shape(const [(8.4, 11.6, 0), (11, 14.2, .4), (15.6, 8.8, 0)], open: true);
}
