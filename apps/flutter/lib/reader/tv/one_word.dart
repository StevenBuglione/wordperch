import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../focus/palette.dart';
import '../focus/word.dart';

class TvOneWord extends StatelessWidget {
  const TvOneWord(
    this.value,
    this.paint, {
    required this.serif,
    required this.phrase,
    required this.resting,
    required this.golden,
    this.place,
    super.key,
  });
  final String value;
  final FocusPaint paint;
  final bool serif, phrase, resting, golden;
  final ({int start, int end, String text})? place;

  static const _reach = 196.0, _side = 96.0, _line = 1080.0;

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
            if (place case final place?) ...[
              _around(
                context,
                before(place.text, place.start),
                ink,
                bottom: box.maxHeight - middle + _reach + 34,
              ),
              _around(
                context,
                after(place.text, place.end),
                ink,
                top: middle + _reach + 30,
              ),
            ],
          ],
        );
      },
    );
  }

  static const _letters = 96;
  static final _space = RegExp(r'\s+');

  static String before(String text, int at) {
    var from = at - _letters;
    if (from > 0) {
      from = text.indexOf(' ', from) + 1;
    } else {
      from = 0;
    }
    final said = text.substring(from.clamp(0, at), at);
    return said.split('\n').last.replaceAll(_space, ' ').trim();
  }

  static String after(String text, int at) {
    var to = at + _letters;
    if (to < text.length) {
      to = text.lastIndexOf(' ', to);
    } else {
      to = text.length;
    }
    final next = text.substring(at, to.clamp(at, text.length));
    return next.split('\n').first.replaceAll(_space, ' ').trim();
  }

  Widget _around(
    BuildContext context,
    String said,
    Color ink, {
    double? top,
    double? bottom,
  }) => Positioned(
    left: _side,
    right: _side,
    top: top,
    bottom: bottom,
    child: AnimatedOpacity(
      opacity: resting ? 1 : 0,
      duration: motion(context, resting ? 420 : 140),
      child: Center(
        child: SizedBox(
          width: _line,
          child: Text(
            said,
            textAlign: TextAlign.center,
            maxLines: 2,
            style: type(
              42,
              book: true,
              height: 1.34,
            ).copyWith(color: ink.withValues(alpha: .7)),
          ),
        ),
      ),
    ),
  );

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
