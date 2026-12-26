import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import 'faded_glass.dart';
import 'riding_title.dart';
import 'small_title.dart';
import 'top_middle.dart';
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
        MediaQuery.textScalerOf(context).scale(landscape ? 28 : 34) * 1.15,
      );

  @override
  Widget build(BuildContext context) => BarRow(
    height: height(context, landscape: landscape),
    gap: gap,
    leading: leading,
    trailing: trailing,
    large: leading != null
        ? null
        : RidingTitle(
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: Semantics(
                header: true,
                child: PhoneTitle(title, landscape: landscape),
              ),
            ),
          ),
    title: leading == null
        ? SettledTitle(SmallTitle(title, shrinks: true))
        : Semantics(header: true, child: SmallTitle(title, shrinks: true)),
  );
}

class BarRow extends StatelessWidget {
  const BarRow({
    required this.title,
    this.leading,
    this.trailing,
    this.large,
    this.height = TopRow.least,
    this.gap = 10,
    super.key,
  });
  final Widget title;
  final Widget? leading, trailing, large;
  final double height, gap;

  @override
  Widget build(BuildContext context) => CustomMultiChildLayout(
    delegate: _BarRowLayout(
      height,
      gap,
      Directionality.of(context),
      TopMiddle.of(context),
    ),
    children: [
      if (large case final large?)
        LayoutId(id: _Part.large, child: BesideGlass(large)),
      LayoutId(id: _Part.title, child: BesideGlass(title)),
      if (leading case final first?) LayoutId(id: _Part.leading, child: first),
      if (trailing case final last?) LayoutId(id: _Part.trailing, child: last),
    ],
  );
}

class PlacedTitle extends StatelessWidget {
  const PlacedTitle(this.title, {this.start = 0, this.end = 0, super.key});
  final Widget title;
  final double start, end;

  @override
  Widget build(BuildContext context) => CustomSingleChildLayout(
    delegate: _PlacedTitleLayout(
      start,
      end,
      Directionality.of(context),
      TopMiddle.of(context),
    ),
    child: title,
  );
}

double titleRoom(double width, double start, double end, double middle) {
  final room = width - start - end;
  return math.max(
    0,
    middle == 0
        ? room
        : math.min(room, TopMiddle.beside(width, middle) - start),
  );
}

double titleStart(
  double width,
  double start,
  double end,
  double title, [
  double middle = 0,
]) {
  if (middle > 0) return start;
  final centred = (width - title) / 2;
  if (centred >= math.max(start, end)) return centred;
  return start == 0 ? 0 : start + (width - start - end - title) / 2;
}

class _PlacedTitleLayout extends SingleChildLayoutDelegate {
  _PlacedTitleLayout(this.start, this.end, this.direction, this.middle);
  final double start, end, middle;
  final TextDirection direction;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      BoxConstraints(
        maxWidth: titleRoom(constraints.maxWidth, start, end, middle),
        maxHeight: constraints.maxHeight,
      );

  @override
  Offset getPositionForChild(Size size, Size child) {
    final left = titleStart(size.width, start, end, child.width, middle);
    return Offset(
      direction == TextDirection.ltr ? left : size.width - left - child.width,
      (size.height - child.height) / 2,
    );
  }

  @override
  bool shouldRelayout(_PlacedTitleLayout old) =>
      old.start != start ||
      old.end != end ||
      old.middle != middle ||
      old.direction != direction;
}

enum _Part { leading, large, title, trailing }

class _BarRowLayout extends MultiChildLayoutDelegate {
  _BarRowLayout(this.height, this.gap, this.direction, this.middle);
  final double height, gap, middle;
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
    if (hasChild(_Part.large)) {
      final large = layoutChild(
        _Part.large,
        BoxConstraints.tightFor(width: room, height: size.height),
      );
      place(_Part.large, start, large, 0);
    }
    final title = layoutChild(
      _Part.title,
      BoxConstraints(
        maxWidth: titleRoom(size.width, start, end, middle),
        maxHeight: size.height,
      ),
    );
    place(
      _Part.title,
      titleStart(size.width, start, end, title.width, middle),
      title,
      within(title),
    );
  }

  @override
  bool shouldRelayout(_BarRowLayout old) =>
      old.height != height ||
      old.gap != gap ||
      old.middle != middle ||
      old.direction != direction;
}
