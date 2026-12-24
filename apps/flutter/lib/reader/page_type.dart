import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'components.dart';
import 'display_options.dart';
import 'reading_session.dart';

TextStyle pageTextStyle(BuildContext context, ReadingSession r) {
  final d = displayOf(context);
  final portrait = d.mobile && !d.short;
  final look = r.look, ink = PageTone.of(context, r).palette(context).ink;
  final normal = type(
    (d.couch
            ? 40.0
            : portrait
            ? 21.0
            : d.mobile
            ? 19.0
            : d.narrow
            ? 22.0
            : 25.0) *
        look.scale,
    book: look.serif,
    optical: (d.mobile || d.panelLayout) && look.serif && r.pageFamily == null,
    bold: MediaQuery.boldTextOf(context) || look.bold,
    color: ink,
    height:
        (d.couch
            ? 1.5
            : portrait
            ? 1.38
            : d.mobile
            ? 31 / 19
            : 1.55) *
        look.spacing,
  );
  return normal.copyWith(
    fontFamily: r.pageFamily,
    letterSpacing: normal.fontSize! * look.letters,
    wordSpacing: normal.fontSize! * look.wordSpace,
  );
}

TextStyle chapterTitleStyle(TextStyle body, {bool tablet = false}) =>
    body.copyWith(
      fontSize: body.fontSize! * (tablet ? 1.56 : 1.68),
      fontWeight: body.fontWeight == FontWeight.w700
          ? FontWeight.w700
          : FontWeight.w500,
      height: 1.12,
    );
