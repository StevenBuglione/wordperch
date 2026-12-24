import 'symbol_pen.dart';

void drawVoice(SymbolPen pen) => pen
  ..ring(9.2, 8.2, 3.7)
  ..trace(
    'M2.7 18.9C2.7 16.2 5.5 14.8 9.2 14.8S15.7 16.2 15.7 18.9'
    'Q15.7 20.4 14.2 20.4H4.2Q2.7 20.4 2.7 18.9Z',
  )
  ..arc(9.2, 8.2, 7.2, -30, 60)
  ..arc(9.2, 8.2, 11, -31, 62);

void drawReadAloud(SymbolPen pen) => pen
  ..shape(const [
    (2.9, 9.2, 1.2),
    (6.3, 9.2, .8),
    (11.4, 4.9, .9),
    (11.4, 19.1, .9),
    (6.3, 14.8, .8),
    (2.9, 14.8, 1.2),
  ])
  ..arc(11, 12, 5.2, -36, 72)
  ..arc(11, 12, 9.2, -40, 80);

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
  ..ring(12, 12, 8.7)
  ..trace('M12 3.3A8.7 8.7 0 0 1 12 20.7Z', ink: SymbolInk.flat);

void drawTurnSlide(SymbolPen pen) => pen
  ..box(7.2, 4.2, 16.8, 19.8, 2.4)
  ..line(3.2, 6.6, 3.2, 17.4)
  ..line(20.8, 6.6, 20.8, 17.4);

void drawTurnScroll(SymbolPen pen) => pen
  ..box(5.2, 7.2, 18.8, 16.8, 2.4)
  ..line(7.6, 3.2, 16.4, 3.2)
  ..line(7.6, 20.8, 16.4, 20.8);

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
  ..line(4, 6.5, 20, 6.5)
  ..trace('M8.9 6.5V5.4Q8.9 3 11.3 3H12.7Q15.1 3 15.1 5.4V6.5')
  ..trace('M5.8 6.5L6.6 18.4Q6.8 21 9.4 21H14.6Q17.2 21 17.4 18.4L18.2 6.5')
  ..line(10, 10.4, 10.2, 17)
  ..line(14, 10.4, 13.8, 17);

void drawEdit(SymbolPen pen) => pen.turned(
  45,
  12,
  12,
  () => pen
    ..shape(const [
      (9.4, .6, 2),
      (14.6, .6, 2),
      (14.6, 18, .7),
      (12, 23.2, .8),
      (9.4, 18, .7),
    ])
    ..line(9.4, 4.8, 14.6, 4.8),
);

void drawCopy(SymbolPen pen) => pen
  ..box(8.4, 8.4, 20.6, 20.6, 3)
  ..trace(
    'M5.5 15.6Q3.4 15.3 3.4 12.6V6.4Q3.4 3.4 6.4 3.4H12.6Q15.3 3.4 15.6 5.5',
  );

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
