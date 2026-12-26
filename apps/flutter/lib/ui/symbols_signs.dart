import 'dart:math' as math;

import 'symbol_pen.dart';

const _head = <Corner>[(5.8, 10, 0), (12, 3.8, .4), (18.2, 10, 0)];

void _arrow(SymbolPen pen, double turn) => pen.turned(
  turn,
  12,
  12,
  () => pen
    ..shape(_head, open: true)
    ..line(12, 4.1, 12, 20.2),
);

void drawArrowUp(SymbolPen pen) => _arrow(pen, 0);
void drawArrowRight(SymbolPen pen) => _arrow(pen, 90);
void drawArrowDown(SymbolPen pen) => _arrow(pen, 180);
void drawArrowLeft(SymbolPen pen) => _arrow(pen, 270);

void drawArrowUpCircle(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..line(12, 16.2, 12, 8)
  ..shape(const [(8.4, 11.3, 0), (12, 7.7, .3), (15.6, 11.3, 0)], open: true);

void drawRedo(SymbolPen pen) => pen
  ..shape(const [(15.4, 4.6, 0), (19.9, 9.1, .4), (15.4, 13.6, 0)], open: true)
  ..trace('M19.6 9.1H9.4A5.1 5.1 0 0 0 9.4 19.3H14.4');

void drawOpenOut(SymbolPen pen) => pen
  ..trace(
    'M10.6 5H7.2Q4.2 5 4.2 8V16.8Q4.2 19.8 7.2 19.8H16Q19 19.8 19 16.8V13.4',
  )
  ..line(11.4, 12.6, 19.6, 4.4)
  ..shape(const [(14.6, 4, 0), (20, 4, .4), (20, 9.4, 0)], open: true);

void drawSignIn(SymbolPen pen) => pen
  ..trace('M11.6 3.6H16.6Q19.6 3.6 19.6 6.6V17.4Q19.6 20.4 16.6 20.4H11.6')
  ..line(3.4, 12, 14, 12)
  ..shape(const [(10.4, 8.1, 0), (14.3, 12, .3), (10.4, 15.9, 0)], open: true);

void drawSignOut(SymbolPen pen) => pen
  ..trace('M12.4 3.6H7.4Q4.4 3.6 4.4 6.6V17.4Q4.4 20.4 7.4 20.4H12.4')
  ..line(10, 12, 20.6, 12)
  ..shape(const [(17, 8.1, 0), (20.9, 12, .3), (17, 15.9, 0)], open: true);

void drawRefresh(SymbolPen pen) => pen
  ..arc(12, 12.4, 8.2, 10, 300)
  ..shape(const [(17.7, 2.4, 0), (17.7, 6.2, .3), (13.9, 6.2, 0)], open: true);

void drawHistory(SymbolPen pen) => pen
  ..arc(12.4, 12, 8.3, -160, 312)
  ..shape(const [(3.3, 4.4, 0), (4.1, 9.2, .3), (8.9, 8.4, 0)], open: true)
  ..shape(const [
    (12.4, 7.2, 0),
    (12.4, 12.2, .3),
    (15.8, 14.2, 0),
  ], open: true);

void drawClock(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..shape(const [(12, 6.8, 0), (12, 12.2, .3), (15.6, 14.3, 0)], open: true);

void drawProgress(SymbolPen pen) => pen.arc(12, 12, 8.3, -90, 270);

void drawCircle(SymbolPen pen) => pen.ring(12, 12, 8.3);
void drawCircleFilled(SymbolPen pen) => pen.dot(12, 12, 9.05);

void drawRadioOn(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..dot(12, 12, 4.9);

void _disc(SymbolPen pen, bool filled) =>
    filled ? pen.dot(12, 12, 9.05) : pen.ring(12, 12, 8.3);

void _on(SymbolPen pen, bool filled, String commands) => pen.add(
  decodeVector([commands]),
  ink: filled ? SymbolInk.gap : SymbolInk.line,
);

void _dotOn(SymbolPen pen, bool filled, double x, double y) => pen.trace(
  'M${x - 1.2} ${y}a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0-2.4 0Z',
  ink: filled ? SymbolInk.cut : SymbolInk.flat,
);

void _done(SymbolPen pen, bool filled) {
  _disc(pen, filled);
  _on(pen, filled, 'M7.9 12.5L10.7 15.3L16.1 8.7');
}

void _alert(SymbolPen pen, bool filled) {
  _disc(pen, filled);
  _on(pen, filled, 'M12 7V12.8');
  _dotOn(pen, filled, 12, 16.5);
}

void _info(SymbolPen pen, bool filled) {
  _disc(pen, filled);
  _on(pen, filled, 'M12 11.3V16');
  _dotOn(pen, filled, 12, 7.9);
}

void _help(SymbolPen pen, bool filled) {
  _disc(pen, filled);
  _on(
    pen,
    filled,
    'M9.3 9.4C9.3 7.8 10.4 6.9 12 6.9S14.7 7.9 14.7 9.4'
    'C14.7 11.4 12 11.5 12 13.4',
  );
  _dotOn(pen, filled, 12, 16.8);
}

void drawDone(SymbolPen pen) => _done(pen, false);
void drawDoneFilled(SymbolPen pen) => _done(pen, true);
void drawAlert(SymbolPen pen) => _alert(pen, false);
void drawAlertFilled(SymbolPen pen) => _alert(pen, true);
void drawInfo(SymbolPen pen) => _info(pen, false);
void drawHelp(SymbolPen pen) => _help(pen, false);
void drawHelpFilled(SymbolPen pen) => _help(pen, true);

void drawClear(SymbolPen pen) {
  _disc(pen, true);
  _on(pen, true, 'M8.7 8.7L15.3 15.3M15.3 8.7L8.7 15.3');
}

void drawRemove(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..line(8, 12, 16, 12);

void drawAdd(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..line(8, 12, 16, 12)
  ..line(12, 8, 12, 16);

final _star = <Corner>[
  for (var i = 0; i < 10; i++)
    (
      12 + (i.isEven ? 10.2 : 4.9) * math.sin(i * math.pi / 5),
      12.7 - (i.isEven ? 10.2 : 4.9) * math.cos(i * math.pi / 5),
      i.isEven ? .7 : .6,
    ),
];

void drawHeart(SymbolPen pen) => pen.trace(
  'M12 20.2C7.2 16.7 3 13.2 3 8.9C3 6.1 5.1 4 7.7 4C9.5 4 11.1 5 12 6.6'
  'C12.9 5 14.5 4 16.3 4C18.9 4 21 6.1 21 8.9C21 13.2 16.8 16.7 12 20.2Z',
);

void drawLike(SymbolPen pen) => pen
  ..box(3, 10.6, 7.2, 20.4, 1.4)
  ..trace(
    'M7.2 11.6L11.1 4.3C11.4 3.7 12 3.4 12.6 3.5C13.8 3.7 14.6 4.8 14.4 6'
    'L13.8 9.4H18.7C20.1 9.4 21.1 10.7 20.8 12.1L19.4 18.6'
    'C19.2 19.7 18.3 20.4 17.2 20.4H9.4C8.3 20.4 7.2 19.6 7.2 18.6',
  );

void drawDislike(SymbolPen pen) => pen.turned(180, 12, 12, () => drawLike(pen));

void drawStar(SymbolPen pen) => pen.shape(_star);
void drawStarFilled(SymbolPen pen) => pen.shape(_star, ink: SymbolInk.solid);

String _spark(double x, double y, double reach) {
  final near = reach * .2, far = reach * .3;
  return 'M$x ${y - reach}'
      'C${x + near} ${y - far} ${x + far} ${y - near} ${x + reach} $y'
      'C${x + far} ${y + near} ${x + near} ${y + far} $x ${y + reach}'
      'C${x - near} ${y + far} ${x - far} ${y + near} ${x - reach} $y'
      'C${x - far} ${y - near} ${x - near} ${y - far} $x ${y - reach}Z';
}

void drawSparkles(SymbolPen pen) => pen
  ..trace(_spark(9.8, 13.4, 7))
  ..add(
    decodeVector([_spark(18.6, 5.4, 2.7)]),
    ink: SymbolInk.solid,
    weight: .5,
  );

void drawGrid(SymbolPen pen) => _grid(pen, SymbolInk.line);
void drawGridFilled(SymbolPen pen) => _grid(pen, SymbolInk.solid);

void _grid(SymbolPen pen, SymbolInk ink) {
  for (final x in const [3.4, 13.6]) {
    for (final y in const [3.4, 13.6]) {
      pen.box(x, y, x + 7, y + 7, 1.9, ink: ink);
    }
  }
}

void drawSort(SymbolPen pen) => pen
  ..line(3, 6.4, 21, 6.4)
  ..line(6.4, 12, 17.6, 12)
  ..line(9.6, 17.6, 14.4, 17.6);

void drawSwap(SymbolPen pen) => pen
  ..line(8, 4.4, 8, 19.6)
  ..shape(const [(4, 8, 0), (8, 4, .3), (12, 8, 0)], open: true)
  ..line(16, 4.4, 16, 19.6)
  ..shape(const [(12, 16, 0), (16, 20, .3), (20, 16, 0)], open: true);

void drawCompare(SymbolPen pen) => pen.turned(90, 12, 12, () => drawSwap(pen));

void drawUnfold(SymbolPen pen) => pen
  ..shape(const [(7.4, 9, 0), (12, 4.4, .4), (16.6, 9, 0)], open: true)
  ..shape(const [(7.4, 15, 0), (12, 19.6, .4), (16.6, 15, 0)], open: true);

void drawSidebar(SymbolPen pen) => pen
  ..box(2.8, 4.4, 21.2, 19.6, 3)
  ..line(9.2, 4.4, 9.2, 19.6);

void drawMenu(SymbolPen pen) => pen
  ..line(3.6, 8.4, 20.4, 8.4)
  ..line(3.6, 15.6, 14, 15.6);

void drawLines(SymbolPen pen) {
  for (final y in const [5.4, 9.8, 14.2, 18.6]) {
    pen.line(4, y, 20, y);
  }
}

void drawNumbers(SymbolPen pen) => pen
  ..shape(
    const [(3.2, 5, 0), (4.8, 3.9, .3), (4.8, 9.6, 0)],
    open: true,
    weight: .8,
  )
  ..add(
    decodeVector([
      'M3 15.7A1.75 1.75 0 0 1 6.5 15.7C6.5 17.4 3.6 18.4 3.2 20.4H6.6',
    ]),
    weight: .8,
  )
  ..line(10.6, 6.8, 20.6, 6.8)
  ..line(10.6, 17.2, 20.6, 17.2);

void drawListAdd(SymbolPen pen) => pen
  ..line(3.6, 6, 20.4, 6)
  ..line(3.6, 12, 11.6, 12)
  ..line(3.6, 18, 9.6, 18)
  ..line(17, 11.8, 17, 19.6)
  ..line(13.1, 15.7, 20.9, 15.7);

void drawListDone(SymbolPen pen) => pen
  ..line(3.6, 6, 20.4, 6)
  ..line(3.6, 12, 11.6, 12)
  ..line(3.6, 18, 8.6, 18)
  ..shape(const [(12.4, 16.2, 0), (15.2, 19, .4), (20.8, 12.2, 0)], open: true);

void drawMoveTop(SymbolPen pen) => pen
  ..line(4.6, 3.8, 19.4, 3.8)
  ..line(12, 20.4, 12, 8.4)
  ..shape(const [(7.4, 12.6, 0), (12, 8, .3), (16.6, 12.6, 0)], open: true);

void drawMoveBottom(SymbolPen pen) =>
    pen.turned(180, 12, 12, () => drawMoveTop(pen));

void _pushed(SymbolPen pen, List<Corner> arrow) => pen
  ..line(3.6, 5, 20.4, 5)
  ..line(11.6, 12, 20.4, 12)
  ..line(3.6, 19, 20.4, 19)
  ..shape(arrow, open: true);

void drawIndent(SymbolPen pen) =>
    _pushed(pen, const [(3.8, 8.9, 0), (6.9, 12, .3), (3.8, 15.1, 0)]);

void drawOutdent(SymbolPen pen) =>
    _pushed(pen, const [(6.9, 8.9, 0), (3.8, 12, .3), (6.9, 15.1, 0)]);

void drawGrip(SymbolPen pen) {
  for (final y in const [6.0, 12.0, 18.0]) {
    pen
      ..dot(9, y, 1.4)
      ..dot(15, y, 1.4);
  }
}

void drawQuote(SymbolPen pen) {
  for (final x in const [0.0, 9.6]) {
    pen
      ..box(3.9 + x, 11.4, 8.7 + x, 16.2, 1.7, ink: SymbolInk.solid)
      ..trace('M${3.9 + x} 13V11.4C${3.9 + x} 9.2 ${5 + x} 7.6 ${7.2 + x} 6.9');
  }
}

void drawExpand(SymbolPen pen) => _corners(pen, out: true);
void drawCollapse(SymbolPen pen) => _corners(pen, out: false);

void _corners(SymbolPen pen, {required bool out}) {
  final tip = out ? 4.0 : 10.4, end = out ? 10.4 : 4.0;
  final arm = out ? 5.4 : -5.4;
  for (final turn in const [90.0, 270.0]) {
    pen.turned(
      turn,
      12,
      12,
      () => pen
        ..line(end, end, tip, tip)
        ..shape([
          (tip + arm, tip, 0),
          (tip, tip, .4),
          (tip, tip + arm, 0),
        ], open: true),
    );
  }
}

void drawFit(SymbolPen pen) => pen
  ..box(2.8, 4.8, 21.2, 19.2, 3)
  ..shape(const [(6.6, 11.6, 0), (6.6, 8.6, .4), (9.6, 8.6, 0)], open: true)
  ..shape(const [
    (17.4, 12.4, 0),
    (17.4, 15.4, .4),
    (14.4, 15.4, 0),
  ], open: true);

void _lens(SymbolPen pen) => pen
  ..ring(10.5, 10.5, 6.7)
  ..line(15.4, 15.4, 20.3, 20.3)
  ..line(7.7, 10.5, 13.3, 10.5);

void drawZoomOut(SymbolPen pen) => _lens(pen);
void drawZoomIn(SymbolPen pen) {
  _lens(pen);
  pen.line(10.5, 7.7, 10.5, 13.3);
}

void drawBackspace(SymbolPen pen) => pen
  ..trace(
    'M8.7 5.2H18.6Q21.4 5.2 21.4 8V16Q21.4 18.8 18.6 18.8H8.7'
    'Q7.4 18.8 6.6 17.9L2.7 13.1Q1.9 12 2.7 10.9L6.6 6.1Q7.4 5.2 8.7 5.2Z',
  )
  ..line(11.6, 9.3, 17, 14.7)
  ..line(17, 9.3, 11.6, 14.7);

void drawStop(SymbolPen pen) =>
    pen.box(6.2, 6.2, 17.8, 17.8, 1.8, ink: SymbolInk.solid);

void drawPauseMarks(SymbolPen pen) => pen
  ..trace(comma, ink: SymbolInk.flat)
  ..line(15.1, 7.7, 15.1, 16.3, weight: 1.6)
  ..line(19.9, 7.7, 19.9, 16.3, weight: 1.6);

const comma =
    'M3.6 11.4A3.3 3.3 0 1 1 10.2 11.8C10.2 15.6 8.4 18.5 5.2 20.1'
    'C4.6 20.4 4 19.7 4.5 19.2C5.9 17.8 6.7 16.4 6.9 14.7'
    'A3.3 3.3 0 0 1 3.6 11.4Z';

void drawBody(SymbolPen pen) => pen
  ..ring(12, 12, 9)
  ..dot(12, 7.4, 1.35)
  ..trace('M7.4 10.2C9 10.8 10.4 11 12 11S15 10.8 16.6 10.2')
  ..trace(
    'M9.4 17.6C10.4 15.6 10.6 13.8 10.6 11M14.6 17.6C13.6 15.6 13.4 13.8 13.4 11M10.6 14H13.4',
  );

void drawScan(SymbolPen pen) {
  for (final turn in const [0.0, 90.0, 180.0, 270.0]) {
    pen.turned(
      turn,
      12,
      12,
      () => pen.shape(const [
        (3.4, 7.6, 0),
        (3.4, 3.4, 3),
        (7.6, 3.4, 0),
      ], open: true),
    );
  }
  pen
    ..line(7.6, 9.4, 16.4, 9.4)
    ..line(7.6, 14.6, 13, 14.6);
}
