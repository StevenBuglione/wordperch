import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import 'riding_title.dart';
import 'title_capsule.dart';
import 'typography.dart';

class TopRow extends StatelessWidget {
  const TopRow(
    this.title, {
    this.leading,
    this.trailing,
    this.landscape = false,
    this.gap = 10,
    super.key,
  });
  final String title;
  final Widget? leading, trailing;
  final bool landscape;
  final double gap;

  static const least = 44.0;

  static double height(BuildContext context, {bool landscape = false}) =>
      math.max(
        least,
        MediaQuery.textScalerOf(context).scale(landscape ? 27 : 36) * 1.15,
      );

  @override
  Widget build(BuildContext context) => CustomMultiChildLayout(
    delegate: _TopRowLayout(
      height(context, landscape: landscape),
      gap,
      Directionality.of(context),
    ),
    children: [
      LayoutId(
        id: _Part.large,
        child: RidingTitle(
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Semantics(
              header: true,
              child: PhoneTitle(title, landscape: landscape),
            ),
          ),
        ),
      ),
      LayoutId(
        id: _Part.small,
        child: WholeOrHidden(child: SettledTitle(TitleCapsule(title))),
      ),
      if (leading case final first?) LayoutId(id: _Part.leading, child: first),
      if (trailing case final last?) LayoutId(id: _Part.trailing, child: last),
    ],
  );
}

enum _Part { leading, large, small, trailing }

class _TopRowLayout extends MultiChildLayoutDelegate {
  _TopRowLayout(this.height, this.gap, this.direction);
  final double height, gap;
  final TextDirection direction;

  @override
  Size getSize(BoxConstraints constraints) =>
      Size(constraints.maxWidth, height);

  @override
  void performLayout(Size size) {
    final loose = BoxConstraints(maxWidth: size.width, maxHeight: size.height);
    Size part(_Part id) => hasChild(id) ? layoutChild(id, loose) : Size.zero;
    final leading = part(_Part.leading), trailing = part(_Part.trailing);
    final start = leading.width == 0 ? 0.0 : leading.width + gap;
    final end = trailing.width == 0 ? 0.0 : trailing.width + gap;
    final room = math.max(0.0, size.width - start - end);
    void place(_Part id, double left, Size piece, double top) => positionChild(
      id,
      Offset(
        direction == TextDirection.ltr ? left : size.width - left - piece.width,
        top,
      ),
    );
    const line = TopRow.least;
    double within(Size piece) => size.height > line * 1.4
        ? (line - piece.height) / 2
        : (size.height - piece.height) / 2;
    if (hasChild(_Part.leading)) {
      place(_Part.leading, 0, leading, within(leading));
    }
    if (hasChild(_Part.trailing)) {
      place(
        _Part.trailing,
        size.width - trailing.width,
        trailing,
        within(trailing),
      );
    }
    final large = layoutChild(
      _Part.large,
      BoxConstraints.tightFor(width: room, height: size.height),
    );
    place(_Part.large, start, large, 0);
    final beside = math.max(start, end);
    final small = layoutChild(
      _Part.small,
      BoxConstraints(
        maxWidth: math.max(0, size.width - 2 * beside),
        maxHeight: size.height,
      ),
    );
    place(_Part.small, (size.width - small.width) / 2, small, within(small));
  }

  @override
  bool shouldRelayout(_TopRowLayout old) =>
      old.height != height || old.gap != gap || old.direction != direction;
}
