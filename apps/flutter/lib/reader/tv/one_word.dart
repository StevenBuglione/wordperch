import 'package:material_ui/material_ui.dart';

import '../focus/palette.dart';
import '../focus/word.dart';

class TvOneWord extends StatelessWidget {
  const TvOneWord(
    this.value,
    this.paint, {
    required this.serif,
    required this.phrase,
    required this.golden,
    super.key,
  });
  final String value;
  final FocusPaint paint;
  final bool serif, phrase, golden;

  static const _reach = 196.0, _line = 1080.0;

  static WordMetrics metrics(
    FocusPaint paint,
    TextScaler scaler, {
    required bool serif,
    required bool golden,
  }) => WordMetrics(
    (serif ? 236 : 208) * paint.scale.clamp(.6, 1.2),
    scaler.clamp(maxScaleFactor: 1.2),
    serif,
    .5,
    centered: !paint.fixed,
    paint: golden ? null : paint,
  );

  @override
  Widget build(BuildContext context) {
    final ink = paint.text;
    return LayoutBuilder(
      builder: (context, box) {
        final middle = box.maxHeight * .47;
        return Stack(
          fit: StackFit.expand,
          children: [
            _bar(ink, middle - _reach),
            _bar(ink, middle + _reach),
            if (paint.fixed && !phrase) ...[
              _tick(ink, middle - _reach),
              _tick(ink, middle + _reach - 22),
            ],
            Positioned(
              left: 0,
              right: 0,
              top: middle - _reach,
              height: 2 * _reach,
              child: Center(
                child: RepaintBoundary(
                  child: FocusWord(
                    metrics(
                      paint,
                      MediaQuery.textScalerOf(context),
                      serif: serif,
                      golden: golden,
                    ),
                    value,
                    phrase: phrase,
                    showAnchor: false,
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }

  Widget _bar(Color ink, double top) => Positioned(
    top: top - 1,
    left: 0,
    right: 0,
    child: Center(
      child: Container(
        width: _line,
        height: 2,
        color: ink.withValues(alpha: .26),
      ),
    ),
  );

  Widget _tick(Color ink, double top) => Positioned(
    top: top,
    left: 0,
    right: 0,
    child: Center(
      child: Container(width: 2, height: 22, color: ink.withValues(alpha: .4)),
    ),
  );
}
