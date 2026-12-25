import 'dart:math' as math;
import 'dart:ui' show clampDouble;

import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../ui/motion.dart';
import '../live/clear.dart';
import '../live/orb.dart';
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
    this.taken = 0,
    this.crown = 0,
    this.calling = false,
    this.side = 34,
    this.anchor,
    super.key,
  });
  final String value;
  final FocusPaint paint;
  final bool defaultSerif, phrase, landscape, preview, resting;
  final WordPlace? place;
  final double taken, crown, side;
  final double? anchor;
  final bool calling;
  static WordMetrics metrics(
    FocusPaint paint,
    TextScaler scaler, {
    required bool defaultSerif,
    required bool landscape,
    required bool phrase,
    double? anchor,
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
      phrase || !paint.fixed ? .5 : anchor ?? design.value(dial) / 100,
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
      anchor: anchor,
    );

    final sheet = PhoneFocusStyle.of(context)?.covered ?? 0;
    final covered = landscape ? 0.0 : sheet;
    final uncovered = covered == 0;
    final taken = uncovered ? this.taken : 0.0;
    return AnimatedPadding(
      padding: EdgeInsetsDirectional.only(
        bottom: covered,
        end: landscape ? sheet : 0,
      ),
      duration: motion(context, 420),
      curve: curve,
      child: LayoutBuilder(
        builder: (context, box) {
          final top = preview ? 0.0 : math.max(80.0, crown);
          final usual = preview || !uncovered
              ? 0.0
              : landscape
              ? math.min(156.0, box.maxHeight * .41)
              : 120.0;
          final gap = design.value(FocusDial.gap) + 12.0;
          final besideOrb = taken + cornerReach;
          final roomy =
              box.maxHeight - top - besideOrb >= spec.size * 1.5 + 2 * gap;
          final bottom = preview || landscape
              ? usual
              : math.max(usual, calling && roomy ? besideOrb : taken);
          final space = math.max(72.0, box.maxHeight - top - bottom);
          final size = math.min(
            spec.size,
            math.max(18.0, (space - 2 * gap) / 1.5),
          );
          final shift = math.max(0.0, (space - 2 * gap - size * 1.5) / 2);
          final base = preview
              ? 0.0
              : landscape
              ? -12.0
              : box.maxHeight < 720 && uncovered
              ? -30.0
              : uncovered
              ? -14.0
              : 0.0;
          final room = math.min(shift, box.maxHeight * .14);
          final inset = size * .75 + gap - box.maxHeight / 2;
          final place = this.place;
          final highest = top + inset;
          final settled = clampDouble(
            base + paint.position * room,
            highest,
            math.max(highest, -bottom - inset),
          );
          final reach = size * .75 + design.value(FocusDial.gap) + 6;
          final floor = box.maxHeight - math.max(usual - 58, taken + 4);
          final crowded =
              uncovered &&
              !preview &&
              !landscape &&
              place != null &&
              taken + 4 > usual - 58;
          final missing =
              box.maxHeight / 2 +
              settled +
              reach +
              WordSurroundings.line(context) +
              1 -
              floor;
          final offset = crowded && missing > 0 && settled - missing >= highest
              ? settled - missing
              : settled;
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
          if (preview) return word;
          final middle = box.maxHeight / 2 + offset;
          final band = Positioned(
            left: landscape ? 78 : 0,
            right: landscape ? 78 : 0,
            top: middle - reach,
            height: reach * 2,
            child: const IgnorePointer(
              child: KeepClear(child: SizedBox.expand()),
            ),
          );
          if (place == null || landscape || !uncovered) {
            return Stack(fit: StackFit.expand, children: [band, word]);
          }
          return Stack(
            fit: StackFit.expand,
            children: [
              WordSurroundings(
                place,
                shown: resting,
                ink: paint.text,
                top: top + 40,
                bottom: floor,
                side: calling ? 14 + cornerReach + 4 : side,
                wordTop: middle - reach,
                wordBottom: middle + reach,
              ),
              band,
              word,
            ],
          );
        },
      ),
    );
  }
}
