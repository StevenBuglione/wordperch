import 'symbol_letters.dart';
import 'symbol_pen.dart';

void drawClose(SymbolPen pen) => pen
  ..line(6.6, 6.6, 17.4, 17.4)
  ..line(17.4, 6.6, 6.6, 17.4);

void drawMore(SymbolPen pen) {
  for (final x in const [5.5, 12.0, 18.5]) {
    pen.line(x - .01, 12, x + .01, 12, weight: 2);
  }
}

const ribbon = <Corner>[
  (6.8, 3.8, 2.4),
  (17.2, 3.8, 2.4),
  (17.2, 20.2, .8),
  (12, 15.9, .8),
  (6.8, 20.2, .8),
];

void drawBookmark(SymbolPen pen) => pen.shape(ribbon);

void drawBookmarkFilled(SymbolPen pen) =>
    pen.shape(ribbon, ink: SymbolInk.solid);

void drawFocus(SymbolPen pen) => pen
  ..line(6, 5.9, 18, 5.9)
  ..line(8.2, 12, 15.8, 12, weight: 2.4)
  ..line(6, 18.1, 18, 18.1);

void drawListen(SymbolPen pen) => pen
  ..trace('M4.2 15.4V12.2A7.8 7.8 0 0 1 19.8 12.2V15.4')
  ..line(5.4, 15.4, 5.4, 18, weight: 2.6)
  ..line(18.6, 15.4, 18.6, 18, weight: 2.6);

void drawPage(SymbolPen pen) => pen
  ..trace(
    'M12 7.2C10.3 5.9 7.8 5.3 5 5.3Q3.4 5.3 3.4 6.9V15.7Q3.4 17.2 4.9 17.2'
    'C7.8 17.2 10.3 17.7 12 19',
  )
  ..trace(
    'M12 7.2C13.7 5.9 16.2 5.3 19 5.3Q20.6 5.3 20.6 6.9V15.7'
    'Q20.6 17.2 19.1 17.2C16.2 17.2 13.7 17.7 12 19',
  )
  ..line(12, 7.2, 12, 19);

void drawContents(SymbolPen pen) {
  for (final y in const [6.6, 12.0, 17.4]) {
    pen
      ..dot(4.7, y, 1.1)
      ..line(8.9, y, 20.2, y);
  }
}

void drawFind(SymbolPen pen) => pen
  ..ring(10.8, 10.8, 6.3)
  ..line(15.4, 15.4, 19.9, 19.9);

void drawTextSize(SymbolPen pen) =>
    pen.add(decodeVector([interAa]), ink: SymbolInk.solid, weight: .1);

void drawAsk(SymbolPen pen) => pen.trace(
  'M12 4C16.9 4 20.4 7.1 20.4 11.1S16.9 18.2 12 18.2'
  'C11.1 18.2 10.2 18.1 9.4 17.9C8.2 18.9 6.8 19.6 5.3 19.8'
  'C4.8 19.9 4.6 19.4 4.9 19C5.5 18.2 5.8 17.3 5.9 16.2'
  'C4.5 14.9 3.6 13.1 3.6 11.1C3.6 7.1 7.1 4 12 4Z',
);

void drawTalk(SymbolPen pen) => pen
  ..line(4.4, 10.4, 4.4, 13.6)
  ..line(8.2, 7.2, 8.2, 16.8)
  ..line(12, 4.4, 12, 19.6)
  ..line(15.8, 8.4, 15.8, 15.6)
  ..line(19.6, 10.4, 19.6, 13.6);

void _notesBeside(SymbolPen pen, double from) => pen
  ..line(from, 7, 20.8, 7)
  ..line(from, 12, 20.8, 12)
  ..line(from, 17, 18.4, 17);

void drawXray(SymbolPen pen) {
  _notesBeside(pen, 15.4);
  pen
    ..ring(7.3, 8.5, 2.7)
    ..trace('M2.8 17.8C2.8 15.4 4.5 14 7.3 14S11.8 15.4 11.8 17.8');
}

const notebook = <Corner>[
  (5.4, 3.6, 1.2),
  (18.6, 3.6, 3.2),
  (18.6, 20.4, 3.2),
  (5.4, 20.4, 1.2),
];

void drawNotebook(SymbolPen pen) => pen
  ..shape(notebook)
  ..line(8.9, 3.6, 8.9, 20.4);

void drawHighlights(SymbolPen pen) {
  _notesBeside(pen, 13);
  pen.shape(const [
    (3.2, 5.8, 1.4),
    (9.4, 5.8, 1.4),
    (9.4, 18.2, .6),
    (6.3, 15.4, .6),
    (3.2, 18.2, .6),
  ]);
}

void drawHighlighter(SymbolPen pen) => pen
  ..turned(
    40,
    12,
    10,
    () => pen
      ..shape(const [
        (9, 1.4, 1.4),
        (15, 1.4, 1.4),
        (15, 12.6, 1),
        (9, 12.6, 1),
      ])
      ..shape(const [
        (10.4, 12.6, 0),
        (13.6, 12.6, 0),
        (13.6, 15.6, .4),
        (10.4, 17.6, .4),
      ], ink: SymbolInk.solid),
  )
  ..line(12.4, 20.2, 20.2, 20.2);

void drawMusic(SymbolPen pen) {
  for (final (x, y) in const [(6.8, 17.6), (16.6, 15.6)]) {
    pen
      ..turned(
        -22,
        x,
        y,
        () => pen.trace(
          'M${x - 2.8} ${y}a2.8 2.2 0 1 0 5.6 0a2.8 2.2 0 1 0-5.6 0',
          ink: SymbolInk.flat,
        ),
      )
      ..line(x + 2, y - .8, x + 2, y - 11.2);
  }
  pen.shape(const [
    (8.8, 6.2, .4),
    (18.6, 4.2, .4),
    (18.6, 6.4, .2),
    (8.8, 8.4, .2),
  ], ink: SymbolInk.solid);
}

void drawAbout(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..line(12, 11.3, 12, 16)
  ..dot(12, 7.9, 1.1);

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

void drawAhead15(SymbolPen pen) => _fifteen(pen, 1);
void drawBack15(SymbolPen pen) => _fifteen(pen, -1);

void _fifteen(SymbolPen pen, int way) {
  double x(double at) => 12 + way * at;
  pen
    ..arc(12, 12.9, 7.9, way > 0 ? -34 : -90, 304)
    ..shape([(x(-2.2), 2.3, 0), (x(.5), 5, .3), (x(-2.2), 7.7, 0)], open: true)
    ..add(decodeVector([interFifteen]), ink: SymbolInk.solid, weight: .22);
}

void drawSentenceBack(SymbolPen pen) => _sentence(pen, 1);
void drawSentenceAhead(SymbolPen pen) => _sentence(pen, -1);

void _sentence(SymbolPen pen, int way) {
  double x(double at) => 12 - way * at;
  pen
    ..line(x(7.8), 7, x(-7.8), 7)
    ..line(x(7.4), 15.4, x(-7.8), 15.4)
    ..shape([(x(4), 11.6, 0), (x(7.8), 15.4, .3), (x(4), 19.2, 0)], open: true);
}

void drawSpeed(SymbolPen pen) => pen
  ..arc(12, 13.2, 8.3, 148, 244)
  ..line(12, 13.2, 15.6, 9.4)
  ..dot(12, 13.2, 1.5);

const moon = 'M10.1 4A8.3 8.3 0 1 0 20 13.9A8.6 8.6 0 0 1 10.1 4Z';

void drawDark(SymbolPen pen) => pen.trace(moon);

void drawSleepTimer(SymbolPen pen) => pen
  ..trace('M8.5 6.2A7.3 7.3 0 1 0 17.8 15.5A8 8 0 0 1 8.5 6.2Z')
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
