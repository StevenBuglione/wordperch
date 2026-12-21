import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import 'conversations.dart';
import 'figure.dart';
import 'figure_companion.dart';
import 'story_replay.dart';
import 'turn_widgets.dart';

class AnswerWorkspace extends StatefulWidget {
  const AnswerWorkspace(
    this.d,
    this.turn,
    this.next,
    this.source,
    this.save,
    this.resume,
    this.exit, {
    required this.frame,
    this.showingSource = false,
    super.key,
  });
  final Display d;
  final bool showingSource;
  final Widget Function(Widget body) frame;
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
    if (kind.recapStep) {
      return widget.frame(StoryReplay(d, t, widget.next, widget.resume));
    }
    final split = d.wide || d.short;
    final hasFigure = kind.interactive && !widget.showingSource;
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
        Example.compare => [
          TurnAction(
            d,
            'Quiz me',
            Icons.lightbulb_outline,
            () => widget.next(Example.quiz),
          ),
        ],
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
    final dock =
        !tv && !d.short && kind.interactive && (!split || hidden || d.h <= 650);
    final column = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!tv && !d.short && (store.active?.turns.length ?? 0) > 1) ...[
          action(
            'Earlier messages',
            earlier ? Icons.expand_more : Icons.chevron_right,
            () => setState(() => earlier = !earlier),
            flat: true,
          ),
          if (earlier)
            for (final old in store.active!.turns.skipLastMessage) ...[
              ReaderQuestion(d, old.prompt),
              gap(7),
              text(old.answer, 17, height: 1.4),
              gap(6),
              text('${old.scope.label} · ${old.model}', 14, color: muted),
              gap(20),
            ],
        ],
        ReaderQuestion(d, t.prompt),
        gap(
          tv
              ? 28
              : d.short
              ? 6
              : 15,
        ),
        text(
          store.stopped && kind == Example.offline ? 'Stopped' : t.title,
          tv
              ? 66
              : d.short
              ? 24
              : d.split
              ? 37
              : 27,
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
                ? 36
                : d.short
                ? 16
                : d.split
                ? 20
                : 17,
            height: tv ? 1.28 : 1.45,
          ),
        if (!tv && (kind == Example.compare || kind == Example.guide))
          TurnLink('Chapter 2 · The map', Icons.menu_book, widget.source),
        if (t.clips.isNotEmpty && !tv) ...[
          gap(12),
          text(t.clips.join('  ·  '), 14, color: gold),
        ],
        if (hasFigure && !split && !hidden) ...[
          gap(14),
          Container(
            padding: EdgeInsets.all(d.split ? 30 : 14),
            decoration: pane(radius: 24, fill: const Color(0x0affffff)),
            child: panel,
          ),
        ],
        gap(tv ? 40 : 18),
        if (!dock) Wrap(runSpacing: 8, spacing: 10, children: follow),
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
      padding: EdgeInsets.symmetric(
        vertical: tv
            ? 8
            : d.short
            ? 4
            : 16,
      ),
      child: content,
    );
    final Widget transcript = Align(
      alignment: tv || (d.split && !d.wide && !earlier)
          ? Alignment.center
          : Alignment.topCenter,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: tv ? 1060 : 716),
        child: Column(
          children: [
            Expanded(
              child: Align(
                alignment: tv || (d.split && !d.wide && !earlier)
                    ? Alignment.center
                    : Alignment.topCenter,
                child: scroll(column),
              ),
            ),
            if (dock)
              Align(
                alignment: Alignment.centerLeft,
                child: SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  padding: const EdgeInsets.symmetric(vertical: 9),
                  child: Row(spacing: 10, children: follow),
                ),
              ),
          ],
        ),
      ),
    );
    if (!split || !hasFigure || hidden) return widget.frame(transcript);
    if (tv || d.short) {
      return widget.frame(
        Row(
          spacing: tv ? 94 : 22,
          children: [
            Expanded(flex: 91, child: transcript),
            Expanded(flex: 109, child: scroll(panel)),
          ],
        ),
      );
    }
    return FigureCompanion(
      d,
      transcript: widget.frame(transcript),
      panel: panel,
      hide: () => setState(() {
        hidden = true;
        wide = false;
      }),
      wide: wide,
      toggle: () => setState(() => wide = !wide),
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
