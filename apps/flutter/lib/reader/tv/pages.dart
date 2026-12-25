import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../page_type.dart';
import '../reading_session.dart';

abstract final class TvPages {
  static const gutter = 112.0;
  static const _side = 96.0, _canvas = 1920.0;
  static const _largestBeside = 50.0;

  static double textSize(BuildContext context, ReadingSession r) =>
      MediaQuery.textScalerOf(
        context,
      ).scale(pageTextStyle(context, r).fontSize!);

  static bool fits(BuildContext context, ReadingSession r) =>
      textSize(context, r) <= _largestBeside;

  static int beside(BuildContext context, ReadingSession r) =>
      r.look.columns == 2 && fits(context, r) ? 2 : 1;

  static double width(ReadingSettings look, int columns) {
    final one = look.tvMeasure;
    if (columns == 1) return one;
    return (_canvas - 2 * _side - (1280 - one).clamp(0, 240)).toDouble();
  }

  static const head = 62.0, headLine = 34.0;
  static const top = 142.0, foot = 186.0;
  static const rowBottom = 54.0, rowHeight = 74.0, rowName = 28.0;
  static const rowClear = 174.0;
  static const lightBehindWords = .045;

  static Color quiet(Color ink) => ink.withValues(alpha: .66);
}
