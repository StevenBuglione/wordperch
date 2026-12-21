import 'dart:math' as math;
import 'dart:ui' show clampDouble;

import 'package:flutter/material.dart';

import '../../domain/focus_design.dart';
import 'palette.dart';
import 'word.dart';

class MobileWord extends StatelessWidget {
  const MobileWord(
    this.value,
    this.paint, {
    required this.defaultSerif,
    required this.phrase,
    required this.landscape,
    this.preview = false,
    super.key,
  });
  final String value;
  final FocusPaint paint;
  final bool defaultSerif, phrase, landscape, preview;
  @override
  Widget build(BuildContext context) {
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
    final scaler = MediaQuery.textScalerOf(context);
    return LayoutBuilder(
      builder: (context, box) {
        final top = preview ? 0.0 : 80.0;
        final bottom = preview
            ? 0.0
            : landscape
            ? 118.0
            : box.maxHeight < 620
            ? 218.0
            : 286.0;
        final space = math.max(72.0, box.maxHeight - top - bottom);
        final gap = design.value(FocusDial.gap) + 12.0;
        final size = math.min(
          preferred,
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
        return Center(
          child: Transform.translate(
            offset: Offset(0, offset),
            child: RepaintBoundary(
              child: FocusWord(
                WordMetrics(
                  size,
                  scaler,
                  serif,
                  .5,
                  centered: !paint.fixed,
                  paint: paint,
                ),
                value,
                phrase: phrase,
              ),
            ),
          ),
        );
      },
    );
  }
}
