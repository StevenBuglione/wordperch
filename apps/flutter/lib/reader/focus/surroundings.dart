import 'package:material_ui/material_ui.dart';

import '../../domain/focus_surroundings.dart';
import '../../kit.dart';
import '../live/clear.dart';
import 'palette.dart';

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
    this.side = 34,
    super.key,
  });
  final WordPlace place;
  final bool shown;
  final Color ink;
  final double top, bottom, wordTop, wordBottom, side;

  static const _size = 20.0, _leading = 1.4;

  static TextScaler _scaler(BuildContext context) =>
      MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.4);

  static double line(BuildContext context) =>
      _scaler(context).scale(_size) * _leading;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scaler = _scaler(context);
      final size = scaler.scale(_size);
      final perLine = ((box.maxWidth - 2 * side) / (size * .45)).floor();
      int lines(double room, int most) =>
          (room / (size * _leading)).floor().clamp(0, most);
      final above = lines(wordTop - top, 4),
          below = lines(bottom - wordBottom, 4);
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
        maxLines: most,
        overflow: TextOverflow.clip,
        style: _face(context),
      );
      return IgnorePointer(
        child: ExcludeSemantics(
          child: AnimatedOpacity(
            opacity: shown ? 1 : 0,
            duration: motion(context, shown ? 420 : 140),
            curve: curve,
            child: Stack(
              children: [
                if (above > 0 && near.before.isNotEmpty)
                  Positioned(
                    left: side,
                    right: side,
                    bottom: box.maxHeight - wordTop,
                    child: _drift(
                      -8,
                      KeepClear(child: words(near.before, above)),
                    ),
                  ),
                if (below > 0 && near.after.isNotEmpty)
                  Positioned(
                    left: side,
                    right: side,
                    top: wordBottom,
                    child: _drift(
                      8,
                      KeepClear(child: words(near.after, below)),
                    ),
                  ),
              ],
            ),
          ),
        ),
      );
    },
  );

  TextStyle _face(BuildContext context) {
    final paint = PhoneFocusStyle.of(context)?.paint;
    final style = type(
      _size,
      book: paint?.design.family != 'inter',
      height: _leading,
      color: ink.withValues(alpha: .56),
    );
    return paint?.font == null
        ? style
        : style.copyWith(fontFamily: paint!.font);
  }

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
