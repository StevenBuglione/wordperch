import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/activity.dart';
import '../../kit.dart';
import '../components.dart';
import '../front/parts.dart' show grouped;
import '../i18n/language.dart';
import '../inbox.dart' show fromAccount;
import '../library_session.dart';
import '../shelves.dart';
import 'panes.dart';
import 'rows.dart';

class CouchActivity extends StatefulWidget {
  const CouchActivity(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchActivity> createState() => _CouchActivityState();
}

class _CouchActivityState extends State<CouchActivity> {
  late Future<ReadingActivity> _stats = _load();

  Future<ReadingActivity> _load() => Activity(widget.session.api).read();

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      bottom: false,
      child: Pending(
        _stats,
        _page,
        retry: () => setState(() => _stats = _load()),
      ),
    ),
  );

  Widget _page(ReadingActivity stats) {
    final words = context.words;
    final periods = {
      'week': words.clientWeek,
      'month': words.clientMonth,
      'year': words.clientYear,
    };
    final facts = [
      ('minutes', words.couchMinutes),
      ('activeDays', words.couchDaysRead),
      ('booksFinished', words.couchFinished),
    ];
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              couchTitle(words.clientReadingActivity),
              gap(34),
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 64,
                children: [
                  Flexible(
                    child: _Number(
                      grouped(context, stats.minutes),
                      words.couchToday,
                      goal: switch (stats.goals['minutesPerDay']) {
                        final int goal when goal > 0 => words.couchGoalMinutes(
                          goal,
                        ),
                        _ => null,
                      },
                    ),
                  ),
                  Flexible(
                    child: _Number('${stats.streak}', words.couchStreak),
                  ),
                ],
              ),
              gap(34),
              Flexible(child: SizedBox(height: 190, child: _Days(stats))),
              gap(40),
              Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  const Expanded(child: SizedBox.shrink()),
                  for (final (_, unit) in facts)
                    Expanded(
                      child: text(
                        unit,
                        CouchText.small,
                        color: muted,
                        lines: 2,
                      ),
                    ),
                ],
              ),
              for (final MapEntry(:key, :value) in periods.entries)
                MergeSemantics(
                  child: Padding(
                    padding: const EdgeInsets.symmetric(vertical: 10),
                    child: Row(
                      children: [
                        Expanded(child: text(value, CouchText.body, lines: 1)),
                        for (final (what, _) in facts)
                          Expanded(
                            child: _Count(
                              stats.periods[key]![what] as int? ?? 0,
                              goal: (key, what) == ('year', 'booksFinished')
                                  ? stats.goals['booksPerYear'] as int?
                                  : null,
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
            ],
          ),
        ),
        const SizedBox(width: 110),
        SizedBox(width: 760, child: _history(stats)),
      ],
    );
  }

  Widget _history(ReadingActivity stats) {
    final words = context.words;
    final local = MaterialLocalizations.of(context);
    if (stats.books.isEmpty) {
      return CouchNote(words.clientBooksAppearHereAsYouRead, null);
    }
    return ListView(
      padding: EdgeInsets.only(top: 52, bottom: CouchScroll.foot(context)),
      children: [
        couchLabel(words.clientHistory),
        for (final (i, book) in stats.books.indexed)
          CouchRow(
            book['title'] as String,
            () => unawaited(
              fromAccount(
                context,
                widget.session,
                book['bookId'] as String,
                widget.open,
              ),
            ),
            detail: [
              words.libraryMinutesShort(
                grouped(context, book['minutes'] as int? ?? 0),
              ),
              if ((book['finishDays'] as List? ?? const <int>[]).lastOrNull
                  case final int day)
                '${words.couchFinished} ${local.formatMediumDate(stats.day(day))}',
            ].join('  ·  '),
            first: i == 0,
            trailing: Icons.chevron_right,
          ),
      ],
    );
  }
}

class _Number extends StatelessWidget {
  const _Number(this.value, this.name, {this.goal});
  final String value, name;
  final String? goal;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(value, 76, bold: true, tracking: -2, height: 1.05),
        text(name, CouchText.small, color: muted, lines: 1),
        if (goal case final line?)
          text(line, CouchText.small, color: muted, lines: 1),
      ],
    ),
  );
}

class _Count extends StatelessWidget {
  const _Count(this.count, {this.goal});
  final int count;
  final int? goal;

  @override
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.baseline,
    textBaseline: TextBaseline.alphabetic,
    spacing: 10,
    children: [
      text(grouped(context, count), CouchText.name, bold: true),
      if (goal case final most? when most > 0)
        Flexible(
          child: text(
            context.words.optionsGoalOf(most),
            CouchText.small,
            color: muted,
            lines: 1,
          ),
        ),
    ],
  );
}

class _Days extends StatelessWidget {
  const _Days(this.stats);
  final ReadingActivity stats;

  static const _shown = 14;

  @override
  Widget build(BuildContext context) {
    final minutes = {
      for (final day in stats.days)
        day['day'] as int: day['minutes'] as int? ?? 0,
    };
    final goal = stats.goals['minutesPerDay'] as int? ?? 30;
    final most = minutes.values.fold(goal, (a, b) => a > b ? a : b);
    final ink = Tones.of(context).ink;
    return ExcludeSemantics(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        spacing: 12,
        children: [
          for (var back = _shown - 1; back >= 0; back--)
            Expanded(
              child: FractionallySizedBox(
                heightFactor:
                    .04 + .96 * (minutes[stats.today - back] ?? 0) / most,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: ink.withValues(
                      alpha: (minutes[stats.today - back] ?? 0) > 0 ? .72 : .14,
                    ),
                    borderRadius: BorderRadius.circular(8),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
