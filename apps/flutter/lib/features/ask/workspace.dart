import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../books.dart';

import 'conversations.dart';
import 'figure.dart';
import 'story_replay.dart';

class AnswerWorkspace extends StatefulWidget {
  const AnswerWorkspace(
    this.d,
    this.turn,
    this.next,
    this.source,
    this.save,
    this.resume,
    this.exit, {
    super.key,
  });
  final Display d;
  final Turn turn;
  final void Function(Example type, {ReadingScope? scope, String? prompt}) next;
  final VoidCallback source, save, resume, exit;
  @override
  State<AnswerWorkspace> createState() => _Workspace();
}

class _Workspace extends State<AnswerWorkspace> {
  bool hidden = false, wide = false, earlier = false;
  Turn get t => widget.turn;
  Display get d => widget.d;
  void changed() => setState(() {});
  void exclude(int id) {
    final rest = t.scope.matches.where((v) => v != id);
    widget.next(
      Example.discover,
      scope: ReadingScope.only(rest),
      prompt: 'Leave out ${books[id].title}.',
    );
  }

  @override
  Widget build(BuildContext context) {
    final store = context.watch<Conversations>();
    final tv = d.couch;
    final kind = t.example!;
    if (kind.recapStep) return StoryReplay(d, t, widget.next, widget.resume);
    final split = d.wide && !d.short;
    final hasFigure = kind.interactive;
    final panel = AnswerFigure(d, t, changed, exclude, widget.source);
    final follow = <Widget>[
      if (hasFigure && hidden)
        action(
          'Show details',
          Icons.view_sidebar_outlined,
          () => setState(() => hidden = false),
          tv: tv,
        ),
      ...switch (kind) {
        Example.bond => [nextButton('Timeline', Example.time)],
        Example.time => [nextButton('What if?', Example.whatIf), saveButton()],
        Example.whatIf => [
          action(
            'Back to the story',
            Icons.chevron_left,
            widget.exit,
            primary: true,
            tv: tv,
          ),
        ],
        Example.discover => [
          if (t.scope.matches.contains(0) && t.scope.matches.contains(3))
            nextButton('Compare the tides', Example.compare)
          else
            action('Read source', Icons.menu_book, widget.source, tv: tv),
          saveButton(),
        ],
        Example.compare => [nextButton('Test me', Example.quiz), saveButton()],
        Example.quiz => [
          if (t.choice == 1) nextButton('Make a study guide', Example.guide),
          nextButton('Review books', Example.compare),
        ],
        Example.wait => [
          action('Stop', Icons.stop, () {
            store.stopped = true;
            widget.next(Example.offline);
          }, tv: tv),
          nextButton('Simulate interruption', Example.offline),
          nextButton('Continue', Example.result),
        ],
        Example.offline => [nextButton('Retry', Example.result)],
        _ => [saveButton()],
      },
    ];
    final column = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!tv && (store.active?.turns.length ?? 0) > 1) ...[
          action(
            'Earlier messages',
            earlier ? Icons.expand_less : Icons.chevron_right,
            () => setState(() => earlier = !earlier),
            flat: true,
          ),
          if (earlier)
            for (final old in store.active!.turns.skipLastMessage) ...[
              text(old.prompt, 17, bold: true),
              gap(7),
              text(old.answer, 17, height: 1.4),
              gap(6),
              text('${old.scope.label} · ${old.model}', 14, color: muted),
              gap(20),
            ],
        ],
        Align(
          alignment: tv ? Alignment.centerLeft : Alignment.centerRight,
          child: Container(
            padding: tv ? EdgeInsets.zero : const EdgeInsets.all(14),
            decoration: tv ? null : pane(radius: 24),
            child: text(t.prompt, tv ? 32 : 17, color: tv ? muted : white),
          ),
        ),
        gap(tv ? 24 : 14),
        text(
          store.stopped && kind == Example.offline ? 'Stopped' : t.title,
          tv
              ? 62
              : d.mobile
              ? 28
              : 34,
          book: true,
        ),
        gap(10),
        if (kind == Example.discover && t.scope.library)
          for (final (i, line) in [
            'The tide gives Mara a deadline at the river gate.',
            'In The Last Light, the missing beacon draws a daughter home.',
            'A World of Tides explains how the Moon sets the water in motion.',
          ].indexed)
            Press(
              'Explore source ${i + 1}',
              () {
                t.event = i;
                setState(() => hidden = false);
              },
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 10),
                child: text(
                  '${i + 1}   $line',
                  tv ? 28 : 19,
                  color: t.event == i ? gold : white,
                  height: 1.35,
                ),
              ),
            )
        else
          text(
            t.answer,
            tv
                ? 33
                : d.mobile
                ? 18
                : 21,
            height: 1.4,
          ),
        if (t.clips.isNotEmpty && !tv) ...[
          gap(12),
          text(t.clips.join('  ·  '), 14, color: gold),
        ],
        if (hasFigure && !split && !hidden) ...[
          gap(14),
          Container(
            padding: const EdgeInsets.all(14),
            decoration: pane(radius: 24),
            child: panel,
          ),
        ],
        gap(tv ? 40 : 18),
        Wrap(runSpacing: 8, spacing: 10, children: follow),
        if (!tv)
          action(
            '${t.model}   ·   Sources & steps',
            Icons.chevron_right,
            () => context.read<AppNavigation>().go(Destination.trace),
            flat: true,
          ),
      ],
    );
    Widget scroll(Widget content) => SingleChildScrollView(
      primary: false,
      padding: const EdgeInsets.only(bottom: 14),
      child: content,
    );
    if (!split || !hasFigure || hidden) {
      return Align(
        alignment: tv ? Alignment.center : Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? 1060 : 720),
          child: scroll(column),
        ),
      );
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!wide) ...[
          Expanded(
            flex: 9,
            child: Align(
              alignment: tv ? Alignment.center : Alignment.topCenter,
              child: scroll(column),
            ),
          ),
          gap(tv ? 72 : 32),
        ],
        Expanded(
          flex: 10,
          child: Container(
            padding: EdgeInsets.symmetric(
              horizontal: tv ? 36 : 22,
              vertical: 10,
            ),
            decoration: tv
                ? null
                : pane(radius: 22, fill: const Color(0x851e1e22)),
            child: Column(
              children: [
                if (!tv)
                  Align(
                    alignment: Alignment.topRight,
                    child: Wrap(
                      children: [
                        circle(
                          wide ? 'Restore size' : 'Expand',
                          wide ? Icons.close_fullscreen : Icons.open_in_full,
                          () => setState(() => wide = !wide),
                          flat: true,
                        ),
                        circle(
                          'Hide details',
                          Icons.close,
                          () => setState(() {
                            hidden = true;
                            wide = false;
                          }),
                          flat: true,
                        ),
                      ],
                    ),
                  ),
                Expanded(child: Center(child: scroll(panel))),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget nextButton(String label, Example type) => action(
    label,
    Icons.chevron_right,
    () => widget.next(type),
    tv: d.couch,
    primary: true,
  );
  Widget saveButton() => action(
    'Save to Notebook',
    Icons.bookmark_outline,
    widget.save,
    tv: d.couch,
    flat: true,
  );
}

extension on List<Turn> {
  Iterable<Turn> get skipLastMessage => take(length - 1);
}
