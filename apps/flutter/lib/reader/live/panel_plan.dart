import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

@immutable
class PanelNeeds {
  const PanelNeeds({
    required this.page,
    required this.orb,
    required this.bottom,
    required this.labels,
    required this.said,
    required this.label,
    required this.headline,
    required this.detail,
    required this.scaler,
  });
  final Size page;
  final Rect orb;
  final double bottom, detail;
  final List<String> labels;
  final String said;
  final TextStyle label, headline;
  final TextScaler scaler;

  @override
  bool operator ==(Object other) =>
      other is PanelNeeds &&
      other.page == page &&
      other.orb == orb &&
      other.bottom == bottom &&
      other.detail == detail &&
      other.said == said &&
      other.label == label &&
      other.headline == headline &&
      other.scaler == scaler &&
      listEquals(other.labels, labels);

  @override
  int get hashCode => Object.hash(page, orb, bottom, detail, said, scaler);
}

class PanelPlan {
  factory PanelPlan(PanelNeeds needs) {
    final PanelNeeds(:page, :orb, :labels, :label, :scaler) = needs;
    final beside = orb.center.dx > page.width / 2 + 1;
    final wide = math.min(page.width - gutter * 2, 400.0);
    final span = wide - inset * 2 + 12;
    final widest = labels
        .map((words) => _wide(words, label, scaler))
        .reduce(math.max);
    final across = [labels.length, 3, 2].firstWhere(
      (count) => span / count >= math.max(narrowest, widest + 6),
      orElse: () => 2,
    );
    final rows = (labels.length / across).ceil();
    final column = span / across;
    final tallest = labels
        .map((words) => _tall(words, label, column - 6, scaler))
        .reduce(math.max);
    final row = face + 8 + tallest;
    final kept = beside ? orb.width + 6 : 0.0;
    final room = wide - inset * 2 - 52 - kept;
    final state =
        _tall(needs.said, needs.headline, room, scaler) + needs.detail;
    final foot = math.max(beside ? orb.height : 52.0, state);
    final arrow = beside ? orb.height / 2 : foot / 2;
    final tall = 22 + rows * row + (rows - 1) * 18 + 16 + foot + 14;
    final right = page.width - (page.width - wide) / 2;
    final bottom = beside
        ? orb.bottom + 14
        : page.height - math.max(needs.bottom, 14);
    final whole = Rect.fromLTRB(right - wide, bottom - tall, right, bottom);
    return PanelPlan._(needs, whole, [
      for (var i = 0; i < labels.length; i++)
        Rect.fromLTWH(
          whole.left + inset - 6 + (i % across) * column,
          whole.top + 22 + (i ~/ across) * (row + 18),
          column,
          row,
        ),
      Rect.fromLTWH(
        whole.left + inset + 2,
        whole.bottom - 14 - foot,
        room,
        foot,
      ),
      Rect.fromLTWH(
        whole.right - inset + 6 - kept - 46,
        whole.bottom - 14 - arrow - 23,
        46,
        46,
      ),
    ]);
  }
  const PanelPlan._(this.needs, this.whole, this.spots);

  factory PanelPlan.reuse(PanelPlan? old, PanelNeeds needs) =>
      old != null && old.needs == needs ? old : PanelPlan(needs);

  static const gutter = 8.0, inset = 20.0, face = 60.0, narrowest = 66.0;
  final PanelNeeds needs;
  final Rect whole;
  final List<Rect> spots;

  BoxConstraints constraints(int i) => i < needs.labels.length
      ? BoxConstraints.tightFor(width: spots[i].width)
      : BoxConstraints.tight(spots[i].size);

  ({Offset center, double own}) emerges(int i, Offset from, double t) {
    final spot = spots[i];
    final center = i < needs.labels.length
        ? spot.topCenter.translate(0, face / 2)
        : spot.center;
    final far = ((center - from).distance / (whole.longestSide * 1.1)).clamp(
      0.0,
      1.0,
    );
    return (center: center, own: Interval(.04 + far * .16, 1).transform(t));
  }

  static double _wide(String words, TextStyle style, TextScaler scaler) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout();
    final wide = painter.minIntrinsicWidth;
    painter.dispose();
    return wide;
  }

  static double _tall(
    String words,
    TextStyle style,
    double wide,
    TextScaler scaler,
  ) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: math.max(1, wide));
    final tall = painter.height;
    painter.dispose();
    return tall;
  }
}
