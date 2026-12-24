import 'dart:math' as math;
import 'dart:ui';

import '../glyphs.dart';
import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class OneLine extends Opening {
  const OneLine();
  @override
  String get id => 'line';
  @override
  Entry get entry => const Entry(birdFades: (2, 2.45), flash: 2.3);

  static final _line = drawnPath(
    'M-420 640C-260 980 60 1010 190 880C300 770 200 660 90 740'
    'C-10 815 90 930 250 860C420 780 250 690 280 601'
    'C325 503 429 462 487 406C538 356 553 301 600 280'
    'C643 259 679 278 709 304C713 308 743 314 765 320'
    'C704 332 685 369 686 418C691 509 641 583 549 615'
    'C540 618 537 621 533 635C524 671 520 708 516 749'
    'C510 708 507 671 498 635C494 623 489 620 477 620'
    'L422 620C531 576 611 526 616 425C582 505 509 529 442 540'
    'C381 549 325 568 280 601',
  ).computeMetrics().single;

  static Offset _at(double along) => onStage(
    _line.getTangentForOffset(within(along, 0, _line.length))!.position,
  );

  @override
  void beforeBird(Stage stage, double t) {
    final long = _line.length;
    final head = inOut(seg(t, .3, 2)) * long;
    final fade = 1 - smooth(seg(t, 2.15, 2.6));
    if (head <= 0 || fade <= 0) return;
    final canvas = stage.canvas, palette = stage.palette;
    final tail = smooth(seg(t, 1.35, 2.05)) * 1890;
    if (head > tail) {
      final drawn = _line.extractPath(tail, head);
      final gold = Gradient.linear(
        const Offset(100, 900),
        const Offset(700, 280),
        [const Color(0xffcf8a30), const Color(0xffffd36b), palette.lineEnd],
        const [0, .55, 1],
      );
      stage.onLogo(() {
        for (final (width, shown) in [
          if (palette.dark) ...const [(22.0, .1), (11.0, .2)],
          (5.5, 1.0),
        ]) {
          canvas.drawPath(
            drawn,
            Paint()
              ..style = PaintingStyle.stroke
              ..strokeCap = StrokeCap.round
              ..strokeJoin = StrokeJoin.round
              ..strokeWidth = width
              ..shader = gold
              ..color = Color.fromRGBO(0, 0, 0, shown * fade),
          );
        }
      });
    }
    if (head >= long) return;
    final tip = _at(head);
    stage.glow(tip.dx, tip.dy, 26, 26, palette.tip, .85);
    stage.glyphs.star(tip.dx, tip.dy, 2.6, 1);
    for (var i = 0; i < 16; i++) {
      final age = (t * 1.7 + i / 16) % 1, at = _at(head - age * 320);
      stage.glyphs.letter(
        Glyphs.at(i * 3),
        at.dx + math.sin(i * 5) * 16 * age,
        at.dy + 26 * age * age + math.cos(i * 3) * 12 * age,
        6 + 2 * math.sin(i),
        i + age * 2,
        .8 * (1 - age) * seg(t, .4, .7),
      );
    }
    stage.glyphs.flush(canvas);
  }
}
