import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/tool_page.dart';
import '../../catalog/samples.dart';
import '../../books.dart';

import 'conversations.dart';
import 'source_picker.dart';

class AnswerFigure extends StatelessWidget {
  const AnswerFigure(
    this.d,
    this.turn,
    this.onChange,
    this.exclude,
    this.source, {
    super.key,
  });
  final Turn turn;
  final Display d;
  final VoidCallback onChange, source;
  final ValueChanged<int> exclude;
  bool get tv => d.couch;
  double get body => tv
      ? 29
      : d.mobile
      ? 16
      : 18;
  void focus(int i) {
    turn.event = i;
    onChange();
  }

  Widget heading(String value) => Padding(
    padding: const EdgeInsets.only(bottom: 18),
    child: text(value, tv ? 44 : 26, book: true),
  );
  @override
  Widget build(BuildContext context) {
    final data = context.read<AppNavigation>().data;
    final selected = turn.event;
    final shots = turn.scope.matches;
    final ids = turn.example == Example.compare || turn.example == Example.quiz
        ? [0, 3]
        : shots;
    final id = ids.isEmpty ? 0 : ids[selected.clamp(0, ids.length - 1)];
    final hasRead = data.reading.started(id) || data.reading.finished(id);
    final quiz = turn.example == Example.quiz,
        compare = turn.example == Example.compare;
    final branch = turn.example == Example.whatIf;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: switch (turn.example) {
        Example.compare || Example.discover || Example.quiz => [
          heading(
            quiz
                ? 'Your answer'
                : compare
                ? 'Two passages'
                : 'Sources',
          ),
          for (final (i, book) in ids.indexed)
            Press(
              quiz ? books[book].title : 'Source ${books[book].title}',
              () {
                if (quiz) {
                  turn.choice = i;
                  onChange();
                } else {
                  focus(i);
                }
              },
              Container(
                margin: const EdgeInsets.only(bottom: 6),
                decoration: pane(
                  radius: 16,
                  fill: quiz ? glass : Colors.transparent,
                  line: (quiz ? turn.choice == i : selected == i)
                      ? gold
                      : Colors.transparent,
                ),
                padding: EdgeInsets.all(tv ? 16 : 8),
                child: Row(
                  children: [
                    Jacket(
                      book,
                      tv
                          ? 61
                          : d.mobile
                          ? 29
                          : 40,
                    ),
                    gap(13),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          if (compare)
                            text(
                              i == 0 ? 'The deadline' : 'The cause',
                              body,
                              bold: true,
                            ),
                          text(
                            books[book].title,
                            body,
                            color: !quiz && selected == i ? gold : white,
                          ),
                          if (!quiz)
                            text(
                              compare
                                  ? 'Chapter ${i == 0 ? 2 : 1}'
                                  : limitOf(data, book),
                              body * .82,
                              color: muted,
                            ),
                        ],
                      ),
                    ),
                    if (!quiz)
                      WpGlyph(
                        selected == i ? Icons.check : Icons.chevron_right,
                        color: muted,
                      ),
                  ],
                ),
              ),
              first: tv && quiz && i == 0,
            ),
          gap(10),
          if (quiz && turn.choice >= 0)
            text(
              turn.choice == 1
                  ? 'Right. The Moon’s pull explains the changing water level.'
                  : 'Look for the science behind the tide. Try again.',
              body,
              color: gold,
            ),
          if (!quiz) ...[
            text(
              hasRead ? 'From the text' : 'From the description',
              body * .86,
              color: gold,
            ),
            gap(7),
            text(
              compare
                  ? (id == 0
                        ? '“One hour for each line.”'
                        : '“As the Moon pulls on the ocean, the level of the water changes.”')
                  : hasRead
                  ? '“${books[id].line}”'
                  : books[id].summary,
              body * 1.16,
              book: true,
              height: 1.35,
            ),
            if (!compare && ids.length > 1)
              Align(
                alignment: Alignment.centerLeft,
                child: action(
                  'Exclude this book',
                  Icons.remove,
                  () => exclude(id),
                  flat: true,
                  tv: tv,
                ),
              ),
          ],
        ],
        Example.bond => [
          heading('Connections'),
          Row(
            children: [
              for (final (i, label) in ['Elin', 'Mara', 'Jory'].indexed) ...[
                if (i > 0) const Expanded(child: Divider(color: gold)),
                Flexible(
                  flex: 5,
                  child: Press(
                    label,
                    () => focus(i),
                    Column(
                      children: [
                        Container(
                          width: tv
                              ? 100
                              : d.mobile
                              ? 54
                              : 76,
                          height: tv
                              ? 100
                              : d.mobile
                              ? 54
                              : 76,
                          decoration: pane(
                            radius: 75,
                            line: selected == i ? gold : Colors.transparent,
                          ),
                          child: WpGlyph(
                            [
                              Icons.menu_book_outlined,
                              Icons.location_on_outlined,
                              Icons.lock_outline,
                            ][i],
                            color: selected == i ? gold : white,
                            size: tv ? 42 : 25,
                          ),
                        ),
                        gap(7),
                        text(label, body * 1.18, book: true),
                        FittedBox(
                          child: text(
                            ['Mother', 'Daughter', 'Gatekeeper'][i],
                            body * .8,
                            color: muted,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ],
          ),
          gap(21),
          text(
            [
              'Elin teaches Mara to read the tide lines.',
              'Mara gives Jory the key after the bell.',
              'Jory stays when his watch is over.',
            ][selected],
            body,
            align: TextAlign.center,
          ),
          gap(14),
          text(
            '“${['One hour for each line.', 'She drew the key from her pocket and held it out to him.', 'He had stayed long past his watch, though no one had asked him to.'][selected]}”',
            body * 1.26,
            book: true,
            align: TextAlign.center,
          ),
          Align(
            alignment: Alignment.centerLeft,
            child: action(
              selected == 0 ? 'Chapter 2' : 'Chapter 6',
              Icons.menu_book,
              source,
              flat: true,
              tint: gold,
              tv: tv,
            ),
          ),
        ],
        Example.time || Example.whatIf => [
          heading(branch ? 'What if?' : 'Timeline'),
          for (final (i, m) in moments.take(3).indexed)
            ToolRow(
              d,
              branch && i == 2 ? 'The key stays with Mara' : m.title,
              () => focus(i),
              checked: i == selected,
              subtitle: i == selected
                  ? (branch && i == 2
                        ? 'Hypothetical · Mara misses the crossing. What might she do next?'
                        : '“${m.passage}”')
                  : 'Chapter ${m.chapter}',
            ),
        ],
        Example.guide => [
          heading('Study guide'),
          for (final (i, label, sub) in [
            (0, 'The deadline', 'Each mark gives Mara an hour.'),
            (1, 'The cause', 'The Moon’s pull changes the water level.'),
            (2, 'Recall', 'Why does this matter to Mara?'),
          ])
            ToolRow(
              d,
              label,
              () => focus(i),
              subtitle: sub,
              checked: i == selected,
            ),
        ],
        _ => [],
      },
    );
  }
}
