import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../ui/adaptive.dart';
import '../../ui/tokens.dart';
import 'room.dart';

abstract final class WideColumn {
  static const reading = 860.0, words = 720.0, whole = double.infinity;

  static double side(BuildContext context, {double most = whole}) {
    if (!displayOf(context).roomy) return UiEdge.page;
    final width = MediaQuery.sizeOf(context).width;
    return math.max(WideRoom.side(width), (width - most) / 2);
  }

  static List<Widget> slivers(
    BuildContext context,
    List<Widget> slivers, {
    double most = reading,
  }) {
    if (!displayOf(context).roomy) return slivers;
    final side = WideColumn.side(context, most: most) - UiEdge.page;
    final around = MediaQuery.of(context);
    return [
      MediaQuery(
        data: around.copyWith(
          size: Size(around.size.width - 2 * side, around.size.height),
        ),
        child: SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: side),
          sliver: SliverMainAxisGroup(slivers: slivers),
        ),
      ),
    ];
  }
}
