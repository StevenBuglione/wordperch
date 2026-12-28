import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoSlidingSegmentedControl;
import 'package:material_ui/material_ui.dart';

import '../data/activity.dart';
import '../data/api.dart';
import '../kit.dart';
import '../ui/expand_mark.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'front/parts.dart' show grouped;
import 'i18n/language.dart';
import 'inbox.dart';
import 'library_session.dart';
import 'reading_goals.dart';
import 'settings/form_sheet.dart';
import 'settings/phone_rows.dart';
import 'settings/reading_progress.dart';
import 'shelves.dart';

class ActivityPage extends StatefulWidget {
  const ActivityPage(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;
  @override
  State<ActivityPage> createState() => _ActivityPage();
}

class _ActivityPage extends State<ActivityPage> {
  late final activity = Activity(widget.session.api);
  String period = 'week';
  @override
  Widget build(BuildContext context) => AccountPanel<ReadingActivity>.list(
    context.words.clientReadingActivity,
    activity.read,
    (context, stats, update, refresh) {
      final data = stats.periods[period]!;
      Future<void> edit() async {
        final form = GoalsForm(activity, stats);
        final saved = await (displayOf(context).mobile
            ? showPhoneForm(context, form)
            : showPanel<bool>(context, form));
        if (saved == true) {
          await update(activity.read);
        }
      }

      Future<void> finish(
        Json row, {
        int? at,
        DateTime? day,
        bool remove = false,
      }) async {
        DateTime? date;
        if (remove) {
          if (!await confirmChange(
            context,
            (w) => w.clientRemoveFinishConfirm,
            (w) => w.clientThisRemovesAFinishFromYourReading,
            (w) => w.commonRemove,
          )) {
            return;
          }
        } else {
          date = displayOf(context).mobile
              ? await pickFinishDate(context, stats.day(stats.today), day)
              : await showDatePicker(
                  context: context,
                  initialDate: day ?? stats.day(stats.today),
                  firstDate: DateTime(1),
                  lastDate: stats.day(stats.today),
                );
          if (date == null) return;
        }
        await update(() async {
          await activity.finish(row['bookId'] as String, at: at, date: date);
          widget.session.refresh();
          return activity.read();
        });
      }

      final editable = !activity.api.isDisplay;
      final phone = displayOf(context).mobile;
      final tone = Tones.of(context);
      return AccountList.builder(
        refresh,
        padding: phone
            ? accountInsets(context)
            : const EdgeInsets.fromLTRB(16, 8, 16, 36),
        itemCount: stats.books.length + 1,
        itemBuilder: (c, index) {
          if (index == 0) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (phone)
                  ReadingProgress(stats, editable ? edit : null)
                else ...[
                  _Daily(stats),
                  if (editable)
                    Align(
                      child: TextButton.icon(
                        onPressed: edit,
                        icon: const WpGlyph(Icons.flag_outlined),
                        label: Text(context.words.clientReadingGoals),
                      ),
                    ),
                  gap(16),
                ],
                if (phone)
                  CupertinoSlidingSegmentedControl<String>(
                    backgroundColor: tone == Tones.paper
                        ? tone.raised
                        : tone.control,
                    thumbColor: tone.isDark
                        ? const Color(0xff636366)
                        : tone == Tones.paper
                        ? Colors.white
                        : tone.raised,
                    groupValue: period,
                    onValueChanged: (v) {
                      if (v != null) setState(() => period = v);
                    },
                    children: {
                      for (final pair in {
                        'week': context.words.clientWeek,
                        'month': context.words.clientMonth,
                        'year': context.words.clientYear,
                      }.entries)
                        pair.key: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 8),
                          child: FittedBox(
                            fit: BoxFit.scaleDown,
                            child: text(
                              pair.value,
                              17,
                              bold: pair.key == period,
                              align: TextAlign.center,
                            ),
                          ),
                        ),
                    },
                  )
                else
                  SegmentedButton<String>(
                    segments: [
                      ButtonSegment(
                        value: 'week',
                        label: Text(context.words.clientWeek),
                      ),
                      ButtonSegment(
                        value: 'month',
                        label: Text(context.words.clientMonth),
                      ),
                      ButtonSegment(
                        value: 'year',
                        label: Text(context.words.clientYear),
                      ),
                    ],
                    showSelectedIcon: false,
                    selected: {period},
                    onSelectionChanged: (v) =>
                        setState(() => period = v.single),
                  ),
                gap(22),
                Wrap(
                  alignment: WrapAlignment.spaceAround,
                  runSpacing: 18,
                  spacing: 8,
                  children: [
                    for (final pair in {
                      'minutes': context.words.couchMinutes,
                      'activeDays': context.words.couchDaysRead,
                      'booksFinished': context.words.settingsFinished,
                    }.entries)
                      Column(
                        children: [
                          text(
                            grouped(context, data[pair.key] as int? ?? 0),
                            28,
                            bold: true,
                          ),
                          text(pair.value, 15, color: muted),
                        ],
                      ),
                  ],
                ),
                if (stats.speed != null) ...[
                  gap(22),
                  text(
                    context.words.settingsActivitySpeed(stats.speed!),
                    16,
                    color: muted,
                    align: TextAlign.center,
                    phone: PhoneText.second,
                  ),
                ],
                gap(phone ? 32 : 44),
                text(
                  context.words.clientHistory,
                  24,
                  bold: true,
                  phone: PhoneText.heading,
                  heading: true,
                ),
                gap(8),
                if (stats.books.isEmpty)
                  Notice(context.words.clientBooksAppearHereAsYouRead),
              ],
            );
          }
          final row = stats.books[index - 1];
          final dates = (row['finishDays'] as List? ?? []).cast<int>(),
              instants = (row['finishes'] as List? ?? []).cast<int>();
          final local = MaterialLocalizations.of(c);
          final minutes = grouped(c, row['minutes'] as int? ?? 0);
          final description = dates.isEmpty
              ? c.words.libraryMinutesShort(minutes)
              : c.words.settingsActivityBook(
                  minutes,
                  local.formatMediumDate(stats.day(dates.last)),
                );
          final entry = ExpansionTile(
            trailing: const ExpandMark(),
            expansionAnimationStyle: phone
                ? AnimationStyle(
                    duration: motion(context, 280),
                    curve: Curves.easeOutCubic,
                  )
                : null,
            key: PageStorageKey(row['bookId']),
            tilePadding: phone
                ? const EdgeInsets.symmetric(horizontal: 20, vertical: 4)
                : null,
            shape: phone ? const Border() : null,
            collapsedShape: phone ? const Border() : null,
            title: phone
                ? text(
                    row['title'] as String,
                    21,
                    tracking: -.23,
                    phone: PhoneText.lead,
                  )
                : Text(row['title'] as String),
            subtitle: phone
                ? text(
                    description,
                    17.5,
                    tracking: -.18,
                    color: muted,
                    phone: PhoneText.body,
                  )
                : Text(description),
            children: [
              ListTile(
                title: Text(context.words.notesOpenBook),
                leading: const WpGlyph(Icons.menu_book),
                onTap: () => fromAccount(
                  c,
                  widget.session,
                  row['bookId'] as String,
                  widget.open,
                ),
              ),
              for (var i = 0; i < dates.length; i++)
                ListTile(
                  title: Text(local.formatFullDate(stats.day(dates[i]))),
                  leading: const WpGlyph(Icons.check),
                  onTap: editable && i < instants.length
                      ? () => finish(
                          row,
                          at: instants[i],
                          day: stats.day(dates[i]),
                        )
                      : null,
                  trailing: editable && i < instants.length
                      ? IconButton(
                          tooltip: context.words.clientRemoveFinish,
                          onPressed: () =>
                              finish(row, at: instants[i], remove: true),
                          icon: const WpGlyph(Icons.remove_circle_outline),
                        )
                      : null,
                ),
              if (editable)
                ListTile(
                  title: Text(context.words.clientAddFinishDate),
                  leading: const WpGlyph(Icons.add),
                  onTap: () => finish(row),
                ),
            ],
          );
          return phone ? PhoneGroup([entry]) : entry;
        },
      );
    },
  );
}

class _Daily extends StatelessWidget {
  const _Daily(this.stats);
  final ReadingActivity stats;
  @override
  Widget build(BuildContext context) {
    final minutes = stats.goals['minutesPerDay'] as int?;
    final books = stats.goals['booksPerYear'] as int?;
    final counts = {
      for (final item in stats.days) item['day']: item['minutes'] as int,
    };
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(26),
        gradient: Tones.of(context).isDark
            ? const LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [Color(0xff40382b), Color(0xff1a1918)],
              )
            : LinearGradient(
                colors: [
                  Tones.of(context).raised,
                  Tones.of(context).surface(context),
                ],
              ),
      ),
      child: Padding(
        padding: const EdgeInsets.all(22),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              context.words.libraryInboxToday,
              16,
              color: muted,
              phone: PhoneText.second,
            ),
            gap(6),
            text(
              minutes == null
                  ? context.words.libraryMinutesShort(stats.minutes)
                  : context.words.settingsMinutesOfGoal(stats.minutes, minutes),
              36,
              label: true,
              phone: PhoneText.page,
            ),
            if (books != null)
              text(
                context.words.settingsGoalBooksLine(
                  stats.periods['year']!['booksFinished'] as int? ?? 0,
                  books,
                ),
                16,
                phone: PhoneText.body,
              ),
            gap(14),
            Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                for (var i = 13; i >= 0; i--)
                  Expanded(
                    child: Builder(
                      builder: (c) {
                        final day = stats.today - i, n = counts[day] ?? 0;
                        final label = c.words.settingsDayMinutes(
                          MaterialLocalizations.of(
                            c,
                          ).formatMediumDate(stats.day(day)),
                          n,
                        );
                        return Tooltip(
                          message: label,
                          child: Container(
                            margin: const EdgeInsets.symmetric(horizontal: 2),
                            height:
                                4 + 44 * (n / (minutes ?? 30)).clamp(0.0, 1.0),
                            decoration: BoxDecoration(
                              color: n == 0
                                  ? Tones.of(context).surface(context)
                                  : Tones.of(context).accent,
                              borderRadius: BorderRadius.circular(6),
                            ),
                          ),
                        );
                      },
                    ),
                  ),
              ],
            ),
            gap(10),
            text(
              context.words.settingsFortnight(stats.streak),
              15,
              color: muted,
            ),
          ],
        ),
      ),
    );
  }
}
