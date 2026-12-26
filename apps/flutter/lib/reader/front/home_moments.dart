import 'package:material_ui/material_ui.dart';

import '../../data/activity.dart';
import '../../data/api/models.g.dart' show HomeHighlight;
import '../../domain/quotation.dart';
import '../../domain/study_entry.dart' show withoutGaps;
import '../../kit.dart';
import '../../ui/whole_words.dart';
import '../chats/words.dart' show monthTitle;
import '../i18n/language.dart';
import 'parts.dart';
import 'reading_length.dart';

class MarkedLine extends StatelessWidget {
  const MarkedLine(this.mark, this.open, {super.key});
  final HomeHighlight mark;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final quote = inQuotes(withoutGaps(mark.quote).trim());
    final when = words.libraryMarkedIn(
      monthTitle(
        context,
        DateTime.fromMillisecondsSinceEpoch(mark.createdAt * 1000),
        DateTime.now(),
      ),
    );
    final large = largeText(context);
    final size = quote.length > 170 || giantText(context)
        ? PhoneText.lead
        : PhoneText.title;
    return Press(
      [quote, mark.bookTitle, when].join(', '),
      open,
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 32),
        child: SizedBox(
          width: double.infinity,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              WholeWords(
                quote,
                size.size,
                room: MediaQuery.sizeOf(context).width - 64,
                book: true,
                tracking: -.45,
                lines: large ? 14 : 8,
              ),
              gap(14),
              text(
                mark.bookTitle,
                PhoneText.second.size,
                weight: FontWeight.w600,
                tracking: -.2,
              ),
              text(when, PhoneText.second.size, color: quiet(context)),
            ],
          ),
        ),
      ),
      radius: UiCorner.group,
      grow: false,
    );
  }
}

class WeekOfReading extends StatelessWidget {
  const WeekOfReading(this.days, this.open, {this.headed = false, super.key});
  final List<({DateTime day, int minutes})> days;
  final VoidCallback open;
  final bool headed;

  static List<({DateTime day, int minutes})> of(ReadingActivity activity) {
    final read = {
      for (final row in activity.days)
        row['day'] as int: (row['minutes'] as num?)?.toInt() ?? 0,
    };
    return [
      for (var day = activity.today - 6; day <= activity.today; day++)
        (day: activity.day(day), minutes: read[day] ?? 0),
    ];
  }

  int get _total => days.fold(0, (sum, day) => sum + day.minutes);

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final total = spellMinutes(context, _total) ?? '';
    if (headed) return _headed(context, total);
    final large = largeText(context);
    return Press(
      '$total ${words.libraryReadThisWeek}',
      open,
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: Flex(
          direction: large ? Axis.vertical : Axis.horizontal,
          mainAxisSize: MainAxisSize.min,
          spacing: large ? 18 : 12,
          crossAxisAlignment: large
              ? CrossAxisAlignment.start
              : CrossAxisAlignment.end,
          children: [
            Flexible(
              fit: large ? FlexFit.loose : FlexFit.tight,
              child: _said(context, total),
            ),
            _WeekBars(days),
          ],
        ),
      ),
      radius: UiCorner.group,
      grow: false,
    );
  }

  Widget _said(BuildContext context, String total) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(
        total,
        PhoneText.heading.size,
        weight: FontWeight.w700,
        tracking: -.55,
      ),
      text(
        context.words.libraryReadThisWeek,
        PhoneText.second.size,
        color: quiet(context),
      ),
    ],
  );

  Widget _headed(BuildContext context, String total) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      FrontHeading(context.words.libraryYourWeek),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: FrontPanel(
          '$total ${context.words.libraryReadThisWeek}',
          open,
          padding: const EdgeInsets.fromLTRB(20, 18, 20, 16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 22,
            children: [
              _said(context, total),
              _WeekBars(days, tall: 100, thick: 20),
            ],
          ),
        ),
      ),
    ],
  );
}

class _WeekBars extends StatelessWidget {
  const _WeekBars(this.days, {this.tall = 54, this.thick});
  final List<({DateTime day, int minutes})> days;
  final double tall;
  final double? thick;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final letters = MaterialLocalizations.of(context).narrowWeekdays;
    final most = days.fold(1, (m, day) => day.minutes > m ? day.minutes : m);
    return Row(
      mainAxisSize: thick == null ? MainAxisSize.min : MainAxisSize.max,
      mainAxisAlignment: thick == null
          ? MainAxisAlignment.start
          : MainAxisAlignment.spaceBetween,
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: thick == null ? 9 : 0,
      children: [
        for (final (i, day) in days.indexed)
          Column(
            mainAxisSize: MainAxisSize.min,
            spacing: 5,
            children: [
              Container(
                width: thick ?? 11,
                height: day.minutes == 0
                    ? 3
                    : 6 + day.minutes / most * (tall - 6),
                decoration: BoxDecoration(
                  color: ink.withValues(
                    alpha: i == days.length - 1 ? .95 : .34,
                  ),
                  borderRadius: BorderRadius.circular(UiCorner.small),
                ),
              ),
              text(
                letters[day.day.weekday % 7],
                PhoneText.note.size,
                color: i == days.length - 1 ? ink : quiet(context),
                height: 1.1,
              ),
            ],
          ),
      ],
    );
  }
}
