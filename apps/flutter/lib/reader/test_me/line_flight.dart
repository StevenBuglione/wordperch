import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

typedef Landed = ({
  String word,
  Offset from,
  Offset to,
  double start,
  bool strays,
});

class LineFlight {
  LineFlight({
    required this.line,
    required this.passage,
    required this.lit,
    required this.width,
    required this.largeAt,
    required this.smallAt,
    required this.scaler,
    required this.ink,
    this.speaker,
    this.speakerAt = Offset.zero,
    this.speakerSize = 40,
    this.landsIn,
    double? largeWidth,
    double? largest,
    this.leading = 1.1,
    this.smallSize = 22,
  }) : bigSize = largest ?? largeSize(line) {
    final big = _painter(TextSpan(text: line, style: large))
      ..layout(maxWidth: largeWidth ?? width);
    settled = _painter(TextSpan(text: passage, style: small))
      ..layout(maxWidth: width);
    final from = passage.indexOf(lit);
    final before = line.indexOf(lit.substring(0, math.min(12, lit.length)));
    var n = 0;
    for (final m in RegExp(r'\S+').allMatches(lit)) {
      words.add((
        word: m[0]!,
        from: largeAt + _spot(big, before + m.start, before + m.end),
        to: smallAt + _spot(settled, from + m.start, from + m.end),
        start: n++ * .007,
        strays: false,
      ));
    }
    _stray();
    middle = words.isEmpty
        ? smallAt
        : words[words.length ~/ 2].to + const Offset(0, 12);
    if (speaker case final name?) {
      final at = passage.indexOf(name);
      if (at >= 0) {
        named = smallAt + _spot(settled, at, at + name.length);
        nameSpan = (at, at + name.length);
      }
    }
    litSpan = (from, from + lit.length);
    height = settled.height;
    big.dispose();
  }

  void _stray() {
    var first = 0;
    while (first < words.length) {
      var next = first + 1;
      while (next < words.length &&
          words[next].from.dy == words[first].from.dy &&
          words[next].to.dy == words[first].to.dy) {
        next++;
      }
      if ((next - first) * 4 <= words.length) {
        for (var i = first; i < next; i++) {
          final w = words[i];
          words[i] = (
            word: w.word,
            from: w.from,
            to: w.to,
            start: w.start,
            strays: true,
          );
        }
      }
      first = next;
    }
  }

  final String line, passage, lit;
  final String? speaker;
  final double width, speakerSize, bigSize, leading, smallSize;
  final Color? landsIn;
  final Offset largeAt, smallAt, speakerAt;
  final TextScaler scaler;
  final Color ink;
  final words = <Landed>[];
  late final TextPainter settled;
  late final Offset middle;
  late final double height;
  late final (int, int) litSpan;
  Offset? named;
  (int, int)? nameSpan;

  static double largeSize(String line) => line.length > 60 ? 38 : 48;
  TextStyle get large => type(
    bigSize,
    book: true,
    color: ink,
    height: leading,
    tracking: leading > 1.12 ? -.5 : -1,
    optical: true,
  );
  TextStyle get small => type(
    smallSize,
    book: true,
    color: landsIn ?? ink,
    height: 1.46,
    optical: true,
  );

  TextPainter _painter(TextSpan span) => TextPainter(
    text: span,
    textDirection: TextDirection.ltr,
    textScaler: scaler,
  );

  static Offset _spot(TextPainter painter, int from, int to) {
    final boxes = painter.getBoxesForSelection(
      TextSelection(baseOffset: from, extentOffset: to),
      boxHeightStyle: ui.BoxHeightStyle.max,
    );
    if (boxes.isEmpty) return Offset.zero;
    return Offset(boxes.first.left, boxes.first.top);
  }

  TextPainter word(String word, TextStyle style) =>
      _painter(TextSpan(text: word, style: style))..layout();

  void dispose() => settled.dispose();
}

class FlightPainter extends CustomPainter {
  FlightPainter(this.flight, this.t, this.shown, {this.appear = 1})
    : super(repaint: Listenable.merge([t, shown]));
  final LineFlight flight;
  final Animation<double> t, shown;
  final double appear;

  @override
  void paint(Canvas canvas, Size size) {
    final f = flight;
    final clear = f.ink.withValues(alpha: 0);
    if (shown.value > 0) {
      final reach = 60 + 760 * Curves.easeOut.transform(shown.value);
      final shade = Paint()
        ..shader = ui.Gradient.radial(
          f.middle - f.smallAt,
          reach,
          [
            f.ink.withValues(alpha: .62 * shown.value),
            f.ink.withValues(alpha: .62 * shown.value),
            clear,
          ],
          const [0, .55, 1],
        );
      final plain = f.small.copyWith();
      final seen = TextStyle(
        fontFamily: plain.fontFamily,
        fontSize: plain.fontSize,
        height: plain.height,
        letterSpacing: plain.letterSpacing,
        fontWeight: plain.fontWeight,
        fontVariations: plain.fontVariations,
        foreground: shade,
      );
      final hidden = f.small.copyWith(color: clear);
      final cuts = [f.litSpan, ?f.nameSpan]
        ..sort((a, b) => a.$1.compareTo(b.$1));
      final spans = <TextSpan>[];
      var at = 0;
      for (final (from, to) in cuts) {
        spans
          ..add(TextSpan(text: f.passage.substring(at, from), style: seen))
          ..add(TextSpan(text: f.passage.substring(from, to), style: hidden));
        at = to;
      }
      spans.add(TextSpan(text: f.passage.substring(at), style: seen));
      final around = TextPainter(
        text: TextSpan(children: spans),
        textDirection: TextDirection.ltr,
        textScaler: f.scaler,
      )..layout(maxWidth: f.width);
      around.paint(canvas, f.smallAt);
      around.dispose();
    }
    final big = f.bigSize;
    for (final word in f.words) {
      final here = ((t.value - word.start) / (1 - .007 * f.words.length)).clamp(
        0.0,
        1.0,
      );
      final gathered = Curves.easeInOutCubic.transform(
        (here * 1.7).clamp(0.0, 1.0),
      );
      final eased = Curves.easeInOutCubic.transform(
        ((here - .28) / .72).clamp(0.0, 1.0),
      );
      final at = Offset(
        word.from.dx + (word.to.dx - word.from.dx) * gathered,
        word.from.dy + (word.to.dy - word.from.dy) * eased,
      );
      if (word.strays && here < 1) {
        final gone = (1 - here / .22).clamp(0.0, 1.0);
        final back = ((here - .8) / .2).clamp(0.0, 1.0);
        if (gone > 0) _word(canvas, word.word, f.large, word.from, 1, gone);
        if (back > 0) _word(canvas, word.word, f.small, word.to, 1, back);
        continue;
      }
      final settle = f.scaler.scale(f.smallSize) * .18 * gathered;
      final scale = 1 + (f.smallSize / big - 1) * gathered;
      if (eased >= 1) {
        _word(canvas, word.word, f.small, at, 1, appear);
      } else {
        _word(
          canvas,
          word.word,
          f.large.copyWith(
            color: Color.lerp(
              f.ink,
              f.landsIn ?? f.ink,
              ((at.dy - f.smallAt.dy + 44) / 26).clamp(0.0, 1.0),
            ),
          ),
          at + Offset(0, settle),
          scale,
          appear,
        );
      }
    }
    if (f.named case final named?) {
      final eased = Curves.easeInOutCubicEmphasized.transform(
        ((t.value - .12) / .88).clamp(0.0, 1.0),
      );
      if (eased <= 0) return;
      final at = Offset.lerp(f.speakerAt, named, eased)!;
      final from = type(
        f.speakerSize,
        weight: FontWeight.w700,
        color: f.ink.withValues(alpha: 1 - eased),
        tracking: -1.4,
        height: 1.1,
        optical: true,
      );
      final to = f.small.copyWith(color: f.ink.withValues(alpha: eased));
      final wide = f.smallSize / f.speakerSize;
      _word(canvas, f.speaker!, from, at, 1 + (wide - 1) * eased, 1);
      _word(canvas, f.speaker!, to, at, (1 + (wide - 1) * eased) / wide, 1);
    }
  }

  void _word(
    Canvas canvas,
    String said,
    TextStyle style,
    Offset at,
    double scale,
    double alpha,
  ) {
    final painter = flight.word(
      said,
      alpha == 1
          ? style
          : style.copyWith(color: style.color!.withValues(alpha: alpha)),
    );
    canvas
      ..save()
      ..translate(at.dx, at.dy)
      ..scale(scale);
    painter.paint(canvas, Offset.zero);
    canvas.restore();
    painter.dispose();
  }

  @override
  bool shouldRepaint(FlightPainter old) =>
      old.flight != flight || old.appear != appear;
}
