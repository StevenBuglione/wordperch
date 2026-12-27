import 'symbol_letters.dart';
import 'symbol_pen.dart';

void drawClose(SymbolPen pen) => pen
  ..line(6.6, 6.6, 17.4, 17.4)
  ..line(17.4, 6.6, 6.6, 17.4);

void drawMore(SymbolPen pen) {
  for (final x in const [3.45, 12.0, 20.55]) {
    pen.line(x - .01, 12, x + .01, 12, weight: 2.95);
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
  ..line(4.9, 5.6, 19.1, 5.6)
  ..line(7.8, 12, 16.2, 12, weight: 2.4)
  ..line(4.9, 18.4, 19.1, 18.4);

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
  ..line(15.4, 15.4, 19.9, 19.9, weight: 1.35);

void drawTextSize(SymbolPen pen) =>
    pen.add(decodeVector([interAa]), ink: SymbolInk.solid, weight: .1);

void drawAsk(SymbolPen pen) => pen.trace(
  'M12 3.4C17.4 3.4 21.2 6.8 21.2 11.2S17.4 19 12 19'
  'C11 19 10 18.9 9.1 18.6C7.8 19.7 6.3 20.4 4.7 20.7'
  'C4.1 20.8 3.9 20.3 4.2 19.8C4.9 18.9 5.2 18 5.3 16.8'
  'C3.7 15.4 2.8 13.4 2.8 11.2C2.8 6.8 6.6 3.4 12 3.4Z',
);

void drawTalk(SymbolPen pen) => pen
  ..line(3, 9.8, 3, 14.2)
  ..line(7.5, 6.4, 7.5, 17.6)
  ..line(12, 3.2, 12, 20.8)
  ..line(16.5, 7.6, 16.5, 16.4)
  ..line(21, 9.8, 21, 14.2);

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

void drawMusic(SymbolPen pen) => pen
  ..ring(6.9, 17.3, 2.5)
  ..ring(16.5, 15.5, 2.5)
  ..trace('M9.4 17.3V7Q9.4 5.7 10.7 5.4L17.6 4Q19 3.7 19 5.1V15.5')
  ..line(9.4, 9.6, 19, 7.7);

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

void drawAhead10(SymbolPen pen) => _seconds(pen, 1, interTen);
void drawBack10(SymbolPen pen) => _seconds(pen, -1, interTen);
void drawAhead15(SymbolPen pen) => _seconds(pen, 1, interFifteen);
void drawBack15(SymbolPen pen) => _seconds(pen, -1, interFifteen);
void drawAhead30(SymbolPen pen) => _seconds(pen, 1, interThirty);

void _seconds(SymbolPen pen, int way, String digits) {
  double x(double at) => 12 + way * at;
  pen
    ..arc(12, 12.9, 7.9, way > 0 ? -34 : -90, 304)
    ..shape([(x(-2.2), 2.3, 0), (x(.5), 5, .3), (x(-2.2), 7.7, 0)], open: true)
    ..add(decodeVector([digits]), ink: SymbolInk.solid, weight: .22);
}

void drawSentenceBack(SymbolPen pen) => _sentence(pen, 1);
void drawSentenceAhead(SymbolPen pen) => _sentence(pen, -1);

void _sentence(SymbolPen pen, int way) {
  double x(double at) => 12 - way * at;
  pen
    ..line(x(7.8), 18.4, x(-7.8), 18.4)
    ..trace(
      'M${x(-7.6)} 13.6C${x(-7.6)} 9 ${x(-4.4)} 5.8 ${x(0)} 5.8'
      'C${x(3.6)} 5.8 ${x(6.4)} 8.2 ${x(7.4)} 12.6',
    )
    ..shape([
      (x(8.8), 8.4, 0),
      (x(7.4), 12.6, .3),
      (x(3.5), 10.7, 0),
    ], open: true);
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
