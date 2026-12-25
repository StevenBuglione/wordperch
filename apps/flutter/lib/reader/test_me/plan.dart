import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/test_me/flight.dart';
import '../../ui/typography.dart';

class LineSizes {
  const LineSizes({
    required this.edge,
    required this.head,
    required this.ask,
    required this.verdict,
    required this.also,
    required this.lines,
    required this.name,
    required this.passage,
    required this.number,
    required this.foot,
  });
  final double edge, head, ask, verdict, also, name, passage, number, foot;
  final List<double> lines;

  static const phone = LineSizes(
    edge: 28,
    head: 66,
    ask: 20,
    verdict: 34,
    also: 17,
    lines: [48, 42, 38, 34, 30, 26, 23, 20, 17, 14, 12, 10],
    name: 44,
    passage: 22,
    number: 256,
    foot: 96,
  );
  static const couch = LineSizes(
    edge: 80,
    head: 24,
    ask: 34,
    verdict: 64,
    also: 29,
    lines: [104, 92, 80, 70, 60, 52, 44, 38, 32],
    name: 76,
    passage: 46,
    number: 400,
    foot: 130,
  );

  static LineSizes of(BuildContext context) =>
      televisionOf(context) ? couch : phone;
}

class LinePlan {
  LinePlan.of(
    BuildContext context, {
    required this.size,
    required String ask,
    required String line,
    int names = 0,
  }) : sizes = LineSizes.of(context),
       _direction = Directionality.of(context),
       scaler = MediaQuery.textScalerOf(context),
       _heading = headingScale(context),
       safe = MediaQuery.paddingOf(context) {
    wide = size.width > size.height;
    final gap = sizes.edge;
    final left = math.max(gap, safe.left), right = math.max(gap, safe.right);
    final room = size.width - left - right;
    headTop = safe.top + sizes.head;
    final column = wide ? room * .58 - gap / 2 : room;
    askArea = Rect.fromLTWH(
      left,
      headTop,
      column,
      _tall(ask, askStyle(Colors.black), column, _heading),
    );
    final bottom =
        size.height - math.max(size.height * (wide ? .06 : .1), safe.bottom);
    final under = askArea.bottom + sizes.ask * .7;
    row = sizes.name * 1.54;
    if (wide) {
      final start = left + column + gap;
      final open = Rect.fromLTRB(start, headTop, size.width - right, bottom);
      answers = Rect.fromCenter(
        center: open.center,
        width: open.width,
        height: math.min(
          open.height,
          names == 0 ? sizes.number * 1.6 : row * names,
        ),
      );
      lineArea = Rect.fromLTRB(left, under, left + column, bottom);
    } else {
      final high = names == 0 ? sizes.number * .95 : row * names;
      final latest = math.max(bottom - high, under);
      final long = LineFlight.large(sizes.lines[7] * 1.5, Colors.black);
      final early = names == 0
          ? math.max(
              size.height * .43,
              under + _tall(line, long, column) + _between,
            )
          : latest;
      final top = math.min(early, latest);
      answers = Rect.fromLTRB(left, top, size.width - right, bottom);
      lineArea = Rect.fromLTRB(left, under, left + column, top - _between);
    }
    if (names > 0) row = math.min(row, answers.height / names);
    lineSize = sizes.lines.firstWhere(
      (size) =>
          _tall(line, LineFlight.large(size, Colors.black), lineArea.width) <=
          lineArea.height,
      orElse: () => sizes.lines.last,
    );
    if (wide) _centre(line);
  }

  void _centre(String line) {
    final tall = _tall(
      line,
      LineFlight.large(lineSize, Colors.black),
      lineArea.width,
    );
    final spare = lineArea.height - tall;
    if (spare <= 0) return;
    askArea = askArea.shift(Offset(0, spare / 2));
    lineArea = lineArea.shift(Offset(0, spare / 2));
  }

  final LineSizes sizes;
  final Size size;
  final EdgeInsets safe;
  final TextScaler scaler, _heading;

  static TextScaler headingScale(BuildContext context) =>
      MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.6);

  final TextDirection _direction;
  late final bool wide;
  late final double headTop, lineSize;
  late final Rect answers;
  late Rect askArea, lineArea;
  late double row;

  TextStyle askStyle(Color ink) =>
      type(sizes.ask, weight: FontWeight.w600, color: ink, tracking: -.45);
  TextStyle verdictStyle(Color ink) => type(
    sizes.verdict,
    weight: FontWeight.w700,
    color: ink,
    tracking: sizes.verdict * -.03,
    height: 1.1,
    optical: true,
  );
  TextStyle alsoStyle(Color ink) => type(sizes.also, color: ink, tracking: -.3);

  static const _between = 18.0;

  double nameSize(String name) {
    final painter = TextPainter(
      text: TextSpan(
        text: name,
        style: LineFlight.nameStyle(sizes.name, Colors.black),
      ),
      textDirection: _direction,
      textScaler: TextScaler.noScaling,
    )..layout();
    final fits = math.min(
      1.0,
      math.min(answers.width * .92 / painter.width, row * .9 / painter.height),
    );
    painter.dispose();
    return sizes.name * fits;
  }

  Offset nameAt(int index, double size) =>
      answers.topLeft + Offset(0, row * index + (row - size * 1.1) / 2);

  ({double top, Rect passage}) told(String verdict, String also, String words) {
    final width = math.min(size.width - askArea.left * 2, sizes.passage * 27);
    final heading =
        _tall(verdict, verdictStyle(Colors.black), width, _heading) +
        (also.isEmpty ? 0 : 6 + _tall(also, alsoStyle(Colors.black), width)) +
        sizes.passage * 1.5;
    final bottom = size.height - safe.bottom - sizes.foot;
    var top = headTop;
    if (wide) {
      final passage = type(sizes.passage, book: true, height: 1.46);
      final whole =
          heading + _tall(words, passage, width) + sizes.passage * 2.4;
      top += math.max(0, (bottom - headTop - whole) / 2);
    }
    return (
      top: top,
      passage: Rect.fromLTRB(
        askArea.left,
        top + heading,
        askArea.left + width,
        bottom,
      ),
    );
  }

  double _tall(
    String words,
    TextStyle style,
    double room, [
    TextScaler? scaler,
  ]) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: _direction,
      textScaler: scaler ?? this.scaler,
    )..layout(maxWidth: room);
    final tall = painter.height;
    painter.dispose();
    return tall;
  }
}
