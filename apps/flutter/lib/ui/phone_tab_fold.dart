import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'navigation_mark.dart';
import 'press.dart';
import 'tones.dart';

typedef DockButton = ({
  String title,
  IconData icon,
  VoidCallback open,
  bool selected,
});

class PhoneTabFold extends InheritedWidget {
  const PhoneTabFold({
    required this.start,
    required this.end,
    required this.progress,
    required this.diameter,
    required this.height,
    required super.child,
    super.key,
  });

  final DockButton start;
  final DockButton? end;
  final double progress, diameter, height;

  static PhoneTabFold? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneTabFold>();

  @override
  bool updateShouldNotify(PhoneTabFold old) =>
      progress != old.progress ||
      height != old.height ||
      diameter != old.diameter ||
      start != old.start ||
      end != old.end;
}

class FoldingTabs extends StatelessWidget {
  const FoldingTabs({
    required this.fold,
    required this.count,
    required this.selected,
    required this.width,
    required this.height,
    required this.unit,
    required this.gutter,
    required this.iconSize,
    required this.middle,
    required this.label,
    super.key,
  });

  final PhoneTabFold fold;
  final int count, selected;
  final double width, height, unit, gutter, iconSize;
  final Widget Function(int) middle;
  final Widget Function(int, bool, Color)? label;

  static const _split = Interval(.01, .45, curve: Curves.easeInOut);
  static const _move = Interval(0, .5, curve: Curves.easeInOut);
  static const _clear = Interval(0, .23, curve: Curves.easeInOut);
  static const _peel = Interval(.02, .22, curve: Curves.easeOut);

  @override
  Widget build(BuildContext context) {
    final t = fold.progress;
    final out = _clear.transform(t);
    final split = _split.transform(t);
    final move = _move.transform(t);
    final diameter = fold.diameter;
    final height = lerpDouble(this.height, fold.height, split)!;
    final inset = (height - diameter) / 2;
    final end = fold.end;
    final last = end == null ? count : count - 1;
    final start = selected >= 0 && selected < last ? selected : 0;
    final tone = Tones.of(context);
    double center(int i) => 4 + gutter + unit * (i + .5);

    Widget endpoint(DockButton button, int i, double x) {
      final ink = button.selected ? GlassSurface.selection(context) : tone.ink;
      final mark = lerpDouble(iconSize, 25, move)!;
      final fade = 1 - out;
      final dy = label == null ? 0.0 : 6.25 * fade;
      final caption = label;
      return PositionedDirectional(
        key: ValueKey(i == last ? 'dock-end' : 'dock-start'),
        start: x - diameter / 2,
        top: inset,
        width: diameter,
        height: diameter,
        child: Press(
          button.title,
          button.open,
          Stack(
            clipBehavior: Clip.none,
            alignment: Alignment.center,
            children: [
              Transform.translate(
                offset: Offset(0, -dy),
                child: NavigationMark(button.icon, ink, mark),
              ),
              if (fade > 0 && caption != null && (i == last || button.selected))
                Positioned(
                  top: diameter / 2 + mark / 2 - dy + 1,
                  width: unit - 4,
                  height: 12,
                  child: Opacity(
                    opacity: fade,
                    child: caption(i, i == selected, ink),
                  ),
                ),
            ],
          ),
        ),
      );
    }

    final startCenter = lerpDouble(center(start), height / 2, move)!;
    final endCenter = lerpDouble(
      center(last),
      width - height / 2,
      _peel.transform(t),
    )!;
    final left = inset * split;
    final size = height - 2 * left;
    final remaining = lerpDouble(width, diameter, split)!;
    final searchDiameter = lerpDouble(height, diameter, _peel.transform(t))!;
    final selectedWidth = lerpDouble(unit + gutter * 1.6, diameter, move)!;
    final selectedHeight = lerpDouble(height - 8, diameter, move)!;
    return SizedBox(
      width: width,
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          if (end != null && left + remaining < endCenter + searchDiameter / 2)
            PositionedDirectional(
              start: endCenter - searchDiameter / 2,
              top: (height - searchDiameter) / 2,
              width: searchDiameter,
              height: searchDiameter,
              child: const GlassSurface.dock(child: SizedBox.expand()),
            ),
          PositionedDirectional(
            start: left,
            top: left,
            width: remaining,
            height: size,
            child: const GlassSurface.dock(child: SizedBox.expand()),
          ),
          if (tone == Tones.phoneDark)
            PositionedDirectional(
              start:
                  (end?.selected ?? false ? endCenter : startCenter) -
                  selectedWidth / 2,
              top: (height - selectedHeight) / 2,
              width: selectedWidth,
              height: selectedHeight,
              child: IgnorePointer(
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: Color.lerp(
                      const Color(0x9112161c),
                      const Color(0x48000000),
                      move,
                    ),
                    borderRadius: BorderRadius.circular(64),
                  ),
                ),
              ),
            ),
          if (out < 1)
            for (int i = 0; i < last; i++)
              if (i != start)
                PositionedDirectional(
                  start:
                      center(i) -
                      unit / 2 -
                      ((center(i) - height / 2) * split * .4),
                  width: unit,
                  height: height - 8,
                  top: 4,
                  child: Opacity(
                    opacity: 1 - out,
                    child: Transform.scale(
                      scale: 1 - .15 * out,
                      child: middle(i),
                    ),
                  ),
                ),
          endpoint(fold.start, start, startCenter),
          if (end != null) endpoint(end, last, endCenter),
        ],
      ),
    );
  }
}
