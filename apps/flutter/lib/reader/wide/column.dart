import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';
import '../../ui/tokens.dart';
import 'room.dart';

abstract final class WideColumn {
  static const reading = 860.0, words = 720.0, whole = double.infinity;
  static const _nearly = 80.0;

  static double talk(double width) {
    final room = width - 2 * WideRoom.side(width);
    return room <= words + _nearly ? whole : words;
  }

  static double side(BuildContext context, {double most = whole}) {
    if (!displayOf(context).roomy) return UiEdge.page;
    final width = MediaQuery.sizeOf(context).width;
    return math.max(WideRoom.side(width), (width - most) / 2);
  }

  static EdgeInsetsDirectional rows(BuildContext context) {
    final start = side(context) - UiEdge.page;
    final scale = MediaQuery.textScalerOf(context).scale(17) / 17;
    final free = MediaQuery.sizeOf(context).width - start;
    return EdgeInsetsDirectional.only(
      start: start,
      end: math.max(start, free - words * scale),
    );
  }

  static EdgeInsets bar(BuildContext context) {
    final edge = displayOf(context).roomy ? side(context) : 16.0;
    return EdgeInsets.fromLTRB(edge, 6, edge, 3);
  }

  static List<Widget> slivers(
    BuildContext context,
    List<Widget> slivers, {
    double most = reading,
  }) => built(context, (_) => slivers, most: most);

  static List<Widget> built(
    BuildContext context,
    List<Widget> Function(BuildContext context) slivers, {
    double most = reading,
  }) {
    if (!displayOf(context).roomy) return slivers(context);
    final side = WideColumn.side(context, most: most) - UiEdge.page;
    final around = MediaQuery.of(context);
    return [
      MediaQuery(
        data: around.copyWith(
          size: Size(around.size.width - 2 * side, around.size.height),
        ),
        child: SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: side),
          sliver: Builder(
            builder: (context) =>
                SliverMainAxisGroup(slivers: slivers(context)),
          ),
        ),
      ),
    ];
  }
}
