import 'dart:math' as math;
import 'dart:ui' show clampDouble;

import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import 'palette.dart';
import 'surroundings.dart';
import 'word.dart';

class MobileWord extends StatelessWidget {
  const MobileWord(
    this.value,
    this.paint, {
    required this.defaultSerif,
    required this.phrase,
    required this.landscape,
    this.preview = false,
    this.place,
    this.resting = false,
    super.key,
  });
  final String value;
  final FocusPaint paint;
  final bool defaultSerif, phrase, landscape, preview, resting;
  final WordPlace? place;
  static WordMetrics metrics(
    FocusPaint paint,
    TextScaler scaler, {
    required bool defaultSerif,
    required bool landscape,
    required bool phrase,
  }) {
    final design = paint.design;
    final serif = design.family == null
        ? defaultSerif
        : design.family != 'inter';
    final preferred =
        (landscape
            ? 52.0
            : serif
            ? 58.0
            : 48.0) *
        paint.scale;
    final dial = landscape ? FocusDial.landscapeAnchor : FocusDial.anchor;
    return WordMetrics(
      preferred,
      scaler,
      serif,
      phrase || !paint.fixed ? .5 : design.value(dial) / 100,
      centered: !paint.fixed,
      paint: paint,
    );
  }

  @override
  Widget build(BuildContext context) {
    final design = paint.design;
    final spec = metrics(
      paint,
      MediaQuery.textScalerOf(context),
      defaultSerif: defaultSerif,
      landscape: landscape,
      phrase: phrase,
    );

    return LayoutBuilder(
      builder: (context, box) {
        final top = preview ? 0.0 : 80.0;
        final bottom = preview
            ? 0.0
            : landscape
            ? math.min(156.0, box.maxHeight * .41)
            : box.maxHeight < 620
            ? 218.0
            : 322.0;
        final space = math.max(72.0, box.maxHeight - top - bottom);
        final gap = design.value(FocusDial.gap) + 12.0;
        final size = math.min(
          spec.size,
          math.max(18.0, (space - 2 * gap) / 1.5),
        );
        final shift = math.max(0.0, (space - 2 * gap - size * 1.5) / 2);
        final base = preview
            ? 0.0
            : landscape
            ? -12.0
            : box.maxHeight < 720
            ? -30.0
            : 0.0;
        final room = math.min(shift, box.maxHeight * .14);
        final inset = size * .75 + gap - box.maxHeight / 2;
        final offset = clampDouble(
          base + paint.position * room,
          top + inset,
          math.max(top + inset, -bottom - inset),
        );
        final word = Center(
          child: Transform.translate(
            offset: Offset(0, offset),
            child: RepaintBoundary(
              child: FocusWord(
                WordMetrics(
                  size,
                  spec.scaler,
                  spec.serif,
                  spec.at,
                  centered: spec.centered,
                  paint: paint,
                ),
                value,
                phrase: phrase,
              ),
            ),
          ),
        );
        final place = this.place;
        if (place == null || landscape || preview) return word;
        final middle = box.maxHeight / 2 + offset;
        final reach = size * .75 + design.value(FocusDial.gap) + 6;
        return Stack(
          fit: StackFit.expand,
          children: [
            WordSurroundings(
              place,
              shown: resting,
              ink: paint.text,
              top: top + 40,
              bottom: box.maxHeight - bottom + 58,
              wordTop: middle - reach,
              wordBottom: middle + reach,
            ),
            word,
          ],
        );
      },
    );
  }
}
