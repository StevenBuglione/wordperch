import 'package:material_ui/material_ui.dart';

import '../../domain/focus_surroundings.dart';
import '../../kit.dart';

typedef WordPlace = ({int start, int end, String text});

class WordSurroundings extends StatelessWidget {
  const WordSurroundings(
    this.place, {
    required this.shown,
    required this.ink,
    required this.top,
    required this.bottom,
    required this.wordTop,
    required this.wordBottom,
    super.key,
  });
  final WordPlace place;
  final bool shown;
  final Color ink;
  final double top, bottom, wordTop, wordBottom;

  static const _size = 20.0, _leading = 1.4, _side = 34.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scaler = MediaQuery.textScalerOf(
        context,
      ).clamp(maxScaleFactor: 1.4);
      final size = scaler.scale(_size);
      final perLine = ((box.maxWidth - 2 * _side) / (size * .45)).floor();
      int lines(double room, int most) =>
          (room / (size * _leading)).floor().clamp(0, most);
      final above = lines(wordTop - top, 3),
          below = lines(bottom - wordBottom, 2);
      final near = focusSurroundings(
        place.text,
        place.start,
        place.end,
        before: (above * perLine * .9).floor(),
        after: (below * perLine * .9).floor(),
      );
      Widget words(String value, int most) => Text(
        value,
        textScaler: scaler,
        textAlign: TextAlign.center,
        maxLines: most == 0 ? 1 : most,
        overflow: TextOverflow.clip,
        style: type(
          _size,
          book: true,
          height: _leading,
          color: ink.withValues(alpha: .56),
        ),
      );
      return IgnorePointer(
        child: ExcludeSemantics(
          child: AnimatedOpacity(
            opacity: shown ? 1 : 0,
            duration: motion(context, shown ? 420 : 140),
            curve: curve,
            child: Stack(
              children: [
                if (near.before.isNotEmpty)
                  Positioned(
                    left: _side,
                    right: _side,
                    bottom: box.maxHeight - wordTop,
                    child: _drift(-8, words(near.before, above)),
                  ),
                if (near.after.isNotEmpty)
                  Positioned(
                    left: _side,
                    right: _side,
                    top: wordBottom,
                    child: _drift(8, words(near.after, below)),
                  ),
              ],
            ),
          ),
        ),
      );
    },
  );

  Widget _drift(double away, Widget child) => Builder(
    builder: (context) => TweenAnimationBuilder<double>(
      tween: Tween(end: shown ? 0 : 1),
      duration: motion(context, shown ? 420 : 140),
      curve: curve,
      child: child,
      builder: (context, gone, child) =>
          Transform.translate(offset: Offset(0, -away * gone), child: child),
    ),
  );
}
