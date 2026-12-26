import 'dart:math' as math;

import 'package:flutter/widgets.dart';

class SpreadEnd extends StatelessWidget {
  const SpreadEnd({
    required this.text,
    required this.under,
    required this.gutter,
    required this.most,
    super.key,
  });
  final Widget text, under;
  final double gutter, most;

  @override
  Widget build(BuildContext context) => CustomMultiChildLayout(
    delegate: _SpreadEndLayout(gutter, most, Directionality.of(context)),
    children: [
      LayoutId(id: _Part.text, child: text),
      LayoutId(id: _Part.under, child: under),
    ],
  );
}

enum _Part { text, under }

class _SpreadEndLayout extends MultiChildLayoutDelegate {
  _SpreadEndLayout(this.gutter, this.most, this.direction);
  final double gutter, most;
  final TextDirection direction;

  @override
  void performLayout(Size size) {
    final column = math.max(0.0, (size.width - gutter) / 2);
    final height = math.min(most, size.height);
    final room = BoxConstraints(
      minWidth: column,
      maxWidth: column,
      maxHeight: height,
    );
    final written = layoutChild(_Part.text, room).height;
    final below = layoutChild(_Part.under, room).height;
    final facing = written + below > height;
    final near = direction == TextDirection.ltr ? 0.0 : column + gutter;
    positionChild(_Part.text, Offset(near, 0));
    positionChild(
      _Part.under,
      facing ? Offset(column + gutter - near, 0) : Offset(near, written),
    );
  }

  @override
  bool shouldRelayout(_SpreadEndLayout old) =>
      old.gutter != gutter || old.most != most || old.direction != direction;
}
