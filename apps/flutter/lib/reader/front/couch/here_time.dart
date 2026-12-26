import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/reading_pace.dart';
import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../reading_length.dart';

String shortTime(ReaderStrings words, int minutes, {bool brief = false}) =>
    minutes < 60
    ? words.couchMinutesShort('$minutes')
    : brief || minutes % 60 == 0 || minutes >= 600
    ? words.couchHoursShort('${(minutes / 60).round()}')
    : words.couchHoursMinutesShort('${minutes ~/ 60}', '${minutes % 60}');

class HereTime {
  const HereTime(this.time, this.share);
  final String? time;
  final double share;

  static HereTime? of(
    BuildContext context,
    CatalogBook book, {
    int? percent,
    bool brief = false,
    ReadingPace? told,
  }) {
    final done = percent ?? book.percent;
    if (done <= 0 || done >= 100) return null;
    final pace = told ?? StyleScope.pace(context);
    final minutes = book.heard != null
        ? minutesLeft(context, book)
        : book.estimate
        ? null
        : switch (book.chapterWordsLeft) {
            final words? => pace.minutes(words, null),
            null => minutesLeft(context, book, pace),
          };
    return HereTime(
      minutes == null || minutes <= 0
          ? null
          : shortTime(context.words, minutes, brief: brief),
      done / 100,
    );
  }

  static HereTime? listening(
    BuildContext context,
    CatalogBook book, {
    int? percent,
  }) => HereTime.of(
    context,
    book,
    percent: percent,
    told: ReadingPace.aloud(StyleScope.of(context)?.settings.rate ?? 1),
  );
}

class HereLine extends StatelessWidget {
  const HereLine(
    this.here, {
    this.size = 21,
    this.bar = const Size(44, 6),
    this.gap = 8,
    this.weight = FontWeight.w600,
    this.timeless,
    this.icon = Icons.play_arrow_rounded,
    super.key,
  });
  final HereTime? here;
  final double size, gap;
  final Size bar;
  final FontWeight weight;
  final String? timeless;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final now = here;
    final says = now == null ? context.words.couchStart : now.time ?? timeless;
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: gap,
      children: [
        WpGlyph(icon, size: size * 1.05, color: ink),
        if (now != null && !bar.isEmpty)
          ClipRRect(
            borderRadius: BorderRadius.circular(bar.height),
            child: SizedBox.fromSize(
              size: bar,
              child: ColoredBox(
                color: ink.withValues(alpha: .32),
                child: FractionallySizedBox(
                  alignment: AlignmentDirectional.centerStart,
                  widthFactor: now.share.clamp(.04, 1),
                  child: ColoredBox(color: ink),
                ),
              ),
            ),
          ),
        if (says != null)
          text(says, size, weight: weight, tracking: -.2, lines: 1),
      ],
    );
    return FittedBox(
      fit: BoxFit.scaleDown,
      alignment: AlignmentDirectional.centerStart,
      child: line,
    );
  }
}
