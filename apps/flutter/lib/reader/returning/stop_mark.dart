import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import '../i18n/language.dart';
import '../page_layout.dart';

class StopMark extends StatelessWidget {
  const StopMark(
    this.layout, {
    required this.start,
    required this.end,
    required this.stop,
    required this.child,
    super.key,
  });
  final PageLayout layout;
  final int start, end, stop;
  final Widget child;

  static const _wide = 3.0, _beside = 11.0;

  PageLine? _line() {
    PageLine? found;
    layout.measureLines(start, end, (line) {
      if (line.at <= stop) found = line;
    });
    return found;
  }

  @override
  Widget build(BuildContext context) {
    final line = _line();
    if (line == null) return child;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        child,
        PositionedDirectional(
          start: -_beside - _wide,
          top: line.top + 2,
          width: _wide,
          height: line.bottom - line.top - 4,
          child: IgnorePointer(
            child: Semantics(
              label: context.words.catchUpStoppedHere,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: gold,
                  borderRadius: BorderRadius.circular(_wide / 2),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
