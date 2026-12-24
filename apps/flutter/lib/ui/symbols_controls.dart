import 'symbol_pen.dart';

void drawVoice(SymbolPen pen) => pen
  ..ring(8.4, 8.4, 3.2)
  ..trace('M2.8 19C2.8 16.2 4.9 14.6 8.4 14.6S14 16.2 14 19')
  ..arc(8.4, 8.4, 7.4, -32, 64)
  ..arc(8.4, 8.4, 11.2, -32, 64);

void drawReadAloud(SymbolPen pen) => pen
  ..shape(const [
    (3.2, 9.4, 1.2),
    (6.6, 9.4, .8),
    (11.2, 5.4, .9),
    (11.2, 18.6, .9),
    (6.6, 14.6, .8),
    (3.2, 14.6, 1.2),
  ])
  ..arc(10.6, 12, 5.2, -36, 72)
  ..arc(10.6, 12, 9, -38, 76);

void drawBrightness(SymbolPen pen) {
  pen.ring(12, 12, 3.5);
  for (var i = 0; i < 8; i++) {
    pen.turned(i * 45, 12, 12, () => pen.dot(12, 4.1, 1.1));
  }
}

void drawLight(SymbolPen pen) {
  pen.ring(12, 12, 4.1);
  for (var i = 0; i < 8; i++) {
    pen.turned(i * 45, 12, 12, () => pen.line(12, 2.6, 12, 4.5));
  }
}

void drawMatch(SymbolPen pen) => pen
  ..box(5.8, 2.8, 18.2, 21.2, 3.2)
  ..ring(12, 12, 3.2)
  ..trace('M12 8.8A3.2 3.2 0 0 1 12 15.2Z', ink: SymbolInk.flat);

void _page(SymbolPen pen) => pen.box(5.4, 3.2, 18.6, 20.8, 2.8);

void _bothWays(SymbolPen pen, double reach) {
  pen.line(12 - reach, 12, 12 + reach, 12);
  for (final way in const [-1, 1]) {
    final tip = 12 + way * (reach + .2), back = tip - way * 2.2;
    pen.shape([(back, 9.8, 0), (tip, 12, .3), (back, 14.2, 0)], open: true);
  }
}

void drawTurnSlide(SymbolPen pen) {
  _page(pen);
  _bothWays(pen, 3.7);
}

void drawTurnScroll(SymbolPen pen) {
  _page(pen);
  pen.turned(90, 12, 12, () => _bothWays(pen, 5.1));
}

void drawTurnCurl(SymbolPen pen) => pen
  ..trace(
    'M10.6 20.8H8.2Q5.4 20.8 5.4 18V6Q5.4 3.2 8.2 3.2H15.8Q18.6 3.2 18.6 6'
    'V12.2',
  )
  ..trace(
    'M18.6 12.2C16.7 13.9 13.6 14 11.2 12.5C12.6 15.4 12.5 18.6 10.6 20.8'
    'C14.9 20.3 18.2 17 18.6 12.2Z',
  );

void drawTurnFade(SymbolPen pen) {
  pen.trace('M12 3.2H8.2Q5.4 3.2 5.4 6V18Q5.4 20.8 8.2 20.8H12');
  final fading = decodeVector([
    'M12 3.2H15.8Q18.6 3.2 18.6 6V18Q18.6 20.8 15.8 20.8H12',
  ]).computeMetrics().first;
  const count = 8;
  for (var i = 1; i < count; i++) {
    final at = fading.getTangentForOffset(fading.length * i / count)!.position;
    pen.dot(at.dx, at.dy, .91);
  }
}

void drawCustomize(SymbolPen pen) => pen
  ..line(3.2, 7.4, 12.2, 7.4)
  ..ring(15, 7.4, 2.7)
  ..line(17.8, 7.4, 20.8, 7.4)
  ..line(3.2, 16.6, 6.2, 16.6)
  ..ring(9, 16.6, 2.7)
  ..line(11.8, 16.6, 20.8, 16.6);

void drawShare(SymbolPen pen) => pen
  ..trace(
    'M8.4 9H7.6Q4.8 9 4.8 11.8V18.2Q4.8 21 7.6 21H16.4Q19.2 21 19.2 18.2'
    'V11.8Q19.2 9 16.4 9H15.6',
  )
  ..line(12, 14.4, 12, 2.9)
  ..shape(const [(8.5, 6.1, 0), (12, 2.6, .3), (15.5, 6.1, 0)], open: true);

void drawDownload(SymbolPen pen) => pen
  ..line(12, 3.2, 12, 14.3)
  ..shape(const [(7.8, 10.4, 0), (12, 14.6, .3), (16.2, 10.4, 0)], open: true)
  ..trace('M3.8 15.6V17.4Q3.8 20.4 6.8 20.4H17.2Q20.2 20.4 20.2 17.4V15.6');

void drawDelete(SymbolPen pen) => pen
  ..line(4.4, 6.8, 19.6, 6.8)
  ..trace('M9.2 6.8V5.7Q9.2 3.7 11.2 3.7H12.8Q14.8 3.7 14.8 5.7V6.8')
  ..trace('M6.2 6.8L7 18.1Q7.2 20.4 9.5 20.4H14.5Q16.8 20.4 17 18.1L17.8 6.8');

void drawEdit(SymbolPen pen) => pen.turned(
  45,
  12,
  12,
  () => pen
    ..shape(const [
      (9.8, 1.6, 1.8),
      (14.2, 1.6, 1.8),
      (14.2, 17.8, .6),
      (12, 22.4, .7),
      (9.8, 17.8, .6),
    ])
    ..line(9.8, 5.4, 14.2, 5.4),
);

void drawCopy(SymbolPen pen) => pen
  ..box(9, 9, 20, 20, 2.8)
  ..trace('M6.2 14.9Q4 14.7 4 12.4V6.6Q4 4 6.6 4H12.4Q14.7 4 14.9 6.2');

void drawCheck(SymbolPen pen) => pen.shape(const [
  (4.7, 12.8, 0),
  (9.8, 17.9, .5),
  (19.3, 6.3, 0),
], open: true);

void drawPlus(SymbolPen pen) => pen
  ..line(12, 4.6, 12, 19.4)
  ..line(4.6, 12, 19.4, 12);

void drawMinus(SymbolPen pen) => pen.line(4.6, 12, 19.4, 12);

void drawChevronLeft(SymbolPen pen) => _chevron(pen, 90);
void drawChevronUp(SymbolPen pen) => _chevron(pen, 180);
void drawChevronRight(SymbolPen pen) => _chevron(pen, 270);
void drawChevronDown(SymbolPen pen) => _chevron(pen, 0);

void _chevron(SymbolPen pen, double turn) => pen.turned(
  turn,
  12,
  12,
  () =>
      pen.shape(const [(5.6, 9, 0), (12, 15.4, .5), (18.4, 9, 0)], open: true),
);
