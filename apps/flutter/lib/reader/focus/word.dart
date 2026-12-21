import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../domain/focus_line.dart';
import '../../kit.dart';
import 'guides.dart';
import 'palette.dart';
import 'recognition.dart';

class WordMetrics {
  const WordMetrics(
    this.size,
    this.scaler,
    this.serif,
    this.at, {
    this.centered = false,
    this.paint,
  });
  static const mobileInset = 14.0;
  final FocusPaint? paint;
  final bool centered;
  final double size, at;
  final TextScaler scaler;
  final bool serif;

  TextSpan span(String value, double points, bool phrase) {
    if (paint case final appearance?) {
      return mobileWordSpan(
        appearance,
        appearance.font ?? (serif ? 'Newsreader' : 'Inter'),
        value,
        points,
        phrase: phrase,
      );
    }
    final pivot = focusPivot(value);
    return TextSpan(
      style: TextStyle(
        fontFamily: serif ? 'Newsreader' : 'Inter',
        color: white,
        fontWeight: FontWeight.w500,
        fontSize: points,
      ),
      children: [
        if (phrase || centered)
          TextSpan(text: value)
        else ...[
          TextSpan(text: value.substring(0, pivot.start)),
          TextSpan(
            text: value.substring(pivot.start, pivot.end),
            style: const TextStyle(color: gold),
          ),
          TextSpan(text: value.substring(pivot.end)),
        ],
      ],
    );
  }

  ({double anchor, double right, double height}) measure(
    String value,
    double points, {
    bool phrase = false,
  }) {
    final painter = TextPainter(
      text: span(value, points, phrase),
      textScaler: scaler,
      textDirection: TextDirection.ltr,
      maxLines: 1,
    )..layout();
    final pivot = paint == null
        ? focusPivot(value)
        : recognitionRange(value, phrase: phrase);
    final center = centered || phrase && paint == null;
    final glyph = pivot == null || center
        ? null
        : painter
              .getBoxesForSelection(
                TextSelection(baseOffset: pivot.start, extentOffset: pivot.end),
              )
              .firstOrNull;
    final x = glyph == null ? painter.width / 2 : glyph.toRect().center.dx;
    final result = (
      anchor: x,
      right: painter.width - x,
      height: painter.height,
    );
    painter.dispose();
    return result;
  }

  double get minimum => paint == null ? size * .7 : math.min(24.0, size * .65);
  Record get fitKey => (
    minimum,
    at,
    centered,
    paint?.font,
    paint?.design.family,
    paint?.weight,
    paint?.highlight,
    paint?.design.value(FocusDial.tracking),
    paint?.design.value(FocusDial.accentWeight),
  );

  bool fits(String value, double room) {
    final m = measure(value, minimum);
    return m.anchor <= room * at && m.right <= room * (1 - at);
  }
}

class FocusWord extends StatelessWidget {
  const FocusWord(
    this.metrics,
    this.value, {
    required this.phrase,
    this.tv = false,
    this.showAnchor = true,
    super.key,
  });
  final WordMetrics metrics;
  final String value;
  final bool phrase, tv, showAnchor;
  @override
  Widget build(BuildContext context) {
    final at = metrics.at;
    final paint = metrics.paint;
    final tick = Visibility(
      visible: showAnchor,
      maintainSize: true,
      maintainAnimation: true,
      maintainState: true,
      child: SizedBox(
        width: tv ? 3 : 2,
        height: tv ? 36 : 18,
        child: const ColoredBox(color: Colors.white38),
      ),
    );
    return Padding(
      padding: EdgeInsets.symmetric(
        horizontal: tv
            ? 120
            : paint == null
            ? 24
            : WordMetrics.mobileInset,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (paint != null)
            FocusGuide(paint, top: true, at: at)
          else
            Align(alignment: Alignment(at * 2 - 1, 0), child: tick),
          SizedBox(
            height: tv ? 168 : metrics.size * 1.5,
            child: LayoutBuilder(
              builder: (c, box) {
                if (value.isEmpty) return const SizedBox.expand();
                final points = metrics.size * (phrase && !tv ? .75 : 1);
                final m = metrics.measure(value, points, phrase: phrase);
                final room = math.max(box.maxWidth - 4, 1.0);
                final scale = [
                  1.0,
                  room * at / math.max(m.anchor, 1.0),
                  room * (1 - at) / math.max(m.right, 1.0),
                  box.maxHeight / math.max(m.height, 1.0),
                ].reduce(math.min);
                final font = points * scale;
                final anchor = scale == 1
                    ? m.anchor
                    : metrics.measure(value, font, phrase: phrase).anchor;
                return Stack(
                  fit: StackFit.expand,
                  children: [
                    Positioned(
                      left: box.maxWidth * at - anchor,
                      top: 0,
                      bottom: 0,
                      child: Center(
                        child: RichText(
                          text: metrics.span(value, font, phrase),
                          textScaler: metrics.scaler,
                          textDirection: TextDirection.ltr,
                          maxLines: 1,
                          softWrap: false,
                        ),
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
          if (paint != null)
            FocusGuide(paint, top: false, at: at)
          else
            Align(alignment: Alignment(at * 2 - 1, 0), child: tick),
        ],
      ),
    );
  }
}
