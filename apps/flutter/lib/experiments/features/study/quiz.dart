import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/samples.dart';
import '../../ui/person_badge.dart';
import '../library/covers.dart';
import 'practice.dart';
import 'practice_session.dart';

const quizRoutes = {
  Destination.sceneQuiz,
  Destination.sceneHint,
  Destination.sceneFeedback,
  Destination.sceneHelp,
  Destination.sceneCoach,
  Destination.scenePortraits,
  Destination.sceneClue,
  Destination.sceneResult,
  Destination.sceneReview,
};

class Quiz extends StatelessWidget {
  const Quiz(this.d, this.route, {super.key});
  final Display d;
  final Destination route;
  @override
  Widget build(BuildContext context) {
    final state = context.watch<QuizSession>();
    if (state.finished) return _Result(d);
    if (route == Destination.sceneCoach || route == Destination.sceneHelp) {
      return _Coach(d, voice: route == Destination.sceneCoach);
    }
    final q = state.card;
    final nav = context.read<AppNavigation>();
    final response = state.correct
        ? 'Exactly. ${q.why}'
        : state.choice != null
        ? 'Try again. ${q.hint}'
        : 'Choose one answer.';
    final row = d.split || d.short || state.step == 1;
    return StudyStage(
      d,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Steps(d, state.step),
          text(
            '${['Quick quiz', 'Who said it?', 'Find the clue'][state.step]}   ·   ${state.step + 1} of 3',
            d.meta,
            color: gold,
          ),
          gap(12),
          text(
            q.prompt,
            d.couch
                ? 62
                : d.split
                ? 42
                : 28,
            book: true,
            height: 1.18,
          ),
          gap(20),
          if (row)
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (int i = 0; i < 3; i++) ...[
                    if (i > 0) gap(d.couch ? 20 : 9),
                    Expanded(child: _Answer(d, i)),
                  ],
                ],
              ),
            )
          else
            for (int i = 0; i < 3; i++) ...[_Answer(d, i), gap(10)],
          SizedBox(
            height: d.couch
                ? 165
                : d.short
                ? 84
                : 110,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                gap(d.short ? 6 : 16),
                Flexible(
                  child: Semantics(
                    liveRegion: true,
                    child: text(
                      response,
                      d.meta * 1.08,
                      color: state.correct
                          ? const Color(0xff86dfad)
                          : state.choice != null
                          ? gold
                          : muted,
                    ),
                  ),
                ),
                if (state.choice != null && !d.couch) _Cite(d, q.source),
              ],
            ),
          ),
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              if (state.correct)
                action(
                  state.step == 2 ? 'Finish' : 'Next',
                  Icons.arrow_forward,
                  state.next,
                  primary: true,
                  first: true,
                  tv: d.couch,
                ),
              action(
                'Explain',
                Icons.chat_bubble_outline,
                () => nav.go(Destination.sceneHelp),
                tv: d.couch,
              ),
              if (!state.correct || !d.mobile)
                action(
                  'Voice',
                  Icons.graphic_eq,
                  () => nav.go(Destination.sceneCoach),
                  tv: d.couch,
                ),
              if (state.choice != null && d.couch) _Cite(d, q.source),
            ],
          ),
        ],
      ),
    );
  }
}

class Steps extends StatelessWidget {
  const Steps(this.d, this.index, {super.key, this.trailing});
  final Display d;
  final int index;
  final Widget? trailing;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 18),
    child: Row(
      children: [
        for (int i = 0; i < 3; i++) ...[
          if (i > 0) gap(6),
          Expanded(
            child: AnimatedContainer(
              duration: motion(context, 180),
              height: d.couch ? 6 : 3,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(6),
                color: i <= index ? gold : Colors.white24,
              ),
            ),
          ),
        ],
        ?trailing,
      ],
    ),
  );
}

class _Answer extends StatelessWidget {
  const _Answer(this.d, this.index);
  final Display d;
  final int index;
  @override
  Widget build(BuildContext context) {
    final q = context.watch<QuizSession>();
    final checked = q.choice == index;
    final color = q.correct ? const Color(0xff86dfad) : gold;
    final label = q.card.choices[index];
    final person = q.step == 1;
    final character = people.where((p) => p.name == label).firstOrNull;
    final badge = PersonBadge(
      StoryMark.from(character?.mark),
      d.short
          ? 46
          : d.couch
          ? 126
          : 58,
    );
    final tag = checked
        ? WpGlyph(
            q.correct ? Icons.check_circle_outline : Icons.replay,
            color: color,
            size: d.meta * 1.24,
          )
        : text('ABC'[index], d.meta, color: muted);
    final title = text(
      label,
      d.couch
          ? 29
          : person && d.mobile
          ? 16
          : 18,
    );
    final tile = Container(
      alignment: Alignment.centerLeft,
      padding: EdgeInsets.symmetric(
        horizontal: person
            ? (d.short
                  ? 6
                  : d.couch
                  ? 18
                  : 8)
            : d.couch
            ? 28
            : 16,
        vertical: person
            ? (d.short
                  ? 6
                  : d.couch
                  ? 18
                  : 8)
            : d.couch
            ? 28
            : 14,
      ),
      decoration: pane(
        fill: checked ? color.withValues(alpha: .13) : glass,
        line: checked ? color : Colors.white12,
        radius: d.couch ? 24 : 17,
      ),
      child: person
          ? d.short
                ? Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      badge,
                      gap(10),
                      Flexible(child: title),
                      if (checked) tag,
                    ],
                  )
                : Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        badge,
                        gap(10),
                        Row(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            if (checked) ...[tag, gap(5)],
                            Flexible(child: title),
                          ],
                        ),
                      ],
                    ),
                  )
          : Row(
              children: [
                tag,
                gap(10),
                Expanded(child: title),
              ],
            ),
    );
    return Semantics(
      selected: checked,
      child: q.correct
          ? tile
          : Press(
              label,
              () => q.answer(index),
              tile,
              first: d.couch && index == 0,
              radius: 18,
            ),
    );
  }
}

class _Cite extends StatelessWidget {
  const _Cite(this.d, this.source);
  final Display d;
  final int source;
  @override
  Widget build(BuildContext context) => action(
    'Read Chapter ${moments[source].chapter} passage',
    Icons.menu_book,
    () =>
        context.read<AppNavigation>().go(Destination.scenePassage, id: source),
    tint: gold,
    flat: true,
    tv: d.couch,
  );
}

class _Coach extends StatefulWidget {
  const _Coach(this.d, {required this.voice});
  final Display d;
  final bool voice;
  @override
  State<_Coach> createState() => _CoachState();
}

class _CoachState extends State<_Coach> {
  String? follow;
  final draft = TextEditingController();
  @override
  void dispose() {
    draft.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final nav = context.read<AppNavigation>();
    final s = context.watch<QuizSession>();
    final q = s.card;
    final ask = [
      'Why not the bell?',
      'Why does the lesson matter?',
      'How does Mara respond?',
    ][s.step];
    final response = [
      'The bell tells Mara when the watch ended. The map tells her when the gate will close. Those are two different clocks.',
      'As the river rises, Mara can use Elin’s lesson to work out how much time Jory has left.',
      'Mara puts the key in Jory’s hand. She trusts him to stay until the gate closes.',
    ][s.step];
    void send(String value) {
      if (value.trim().isEmpty) return;
      setState(() => follow = value.trim());
      draft.clear();
    }

    return StudyStage(
      d,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            '${widget.voice ? "Voice" : "Side chat"}   ·   Question ${s.step + 1}',
            d.meta,
            color: gold,
          ),
          if (widget.voice)
            const WpGlyph(Icons.graphic_eq, size: 64, color: gold),
          gap(14),
          text(follow ?? q.prompt, d.titleSize, book: true),
          gap(16),
          text(
            follow != null ? response : '${q.why} ${moments[q.source].detail}',
            d.meta * 1.2,
            height: 1.4,
          ),
          _Cite(d, q.source),
          gap(12),
          if (follow == null)
            action(
              ask,
              Icons.chat_bubble_outline,
              () => send(ask),
              tv: d.couch,
            ),
          if (!d.couch && !widget.voice)
            TextField(
              controller: draft,
              onSubmitted: send,
              decoration: InputDecoration(
                hintText: 'Ask a follow-up',
                suffixIcon: IconButton(
                  tooltip: 'Send follow-up',
                  onPressed: () => send(draft.text),
                  icon: const WpGlyph(Icons.arrow_upward),
                ),
              ),
            ),
          gap(18),
          action(
            'Back to quiz',
            Icons.arrow_back,
            () {
              if (nav
                  .stack(nav.active)
                  .any(
                    (v) => quizRoutes.contains(v.target) && v != nav.current,
                  )) {
                nav.back();
              } else {
                nav.go(Destination.sceneQuiz);
              }
            },
            tv: d.couch,
            primary: true,
            first: true,
          ),
        ],
      ),
    );
  }
}

class _Result extends StatelessWidget {
  const _Result(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final s = context.watch<QuizSession>();
    final nav = context.read<AppNavigation>();
    if (!s.reviewed && nav.current.target == Destination.sceneReview) {
      final q = s.reviewing;
      return StudyStage(
        d,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text('One more look', d.meta, color: gold),
            gap(16),
            text(q.prompt, d.titleSize, book: true),
            gap(20),
            if (!s.showed)
              action(
                'Show answer',
                Icons.replay,
                s.reveal,
                tv: d.couch,
                primary: true,
                first: true,
              )
            else ...[
              text('${q.choices[q.answer]}. ${q.why}', d.meta * 1.25),
              _Cite(d, q.source),
              gap(16),
              action(
                s.review + 1 == s.missed.length ? 'Got it' : 'Next card',
                Icons.check,
                () {
                  s.remember();
                  if (s.reviewed && nav.stack(nav.active).length > 2) {
                    nav.back();
                  }
                },
                primary: true,
                first: true,
                tv: d.couch,
              ),
            ],
          ],
        ),
      );
    }
    final perfect = s.score == 3;
    return StudyStage(
      d,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Steps(d, 2),
          text('Quick quiz   ·   Complete', d.meta, color: gold),
          gap(14),
          text(
            perfect ? 'Three for three' : 'You got there',
            d.titleSize,
            book: true,
          ),
          gap(14),
          text(
            perfect
                ? 'You found every clue on the first try.'
                : '${s.score} of 3 on the first try. You worked out the rest.',
            d.meta * 1.18,
          ),
          gap(20),
          if (!s.reviewed) ...[
            action(
              'Review a tricky one',
              Icons.replay,
              () => nav.go(Destination.sceneReview),
              tv: d.couch,
              primary: true,
              first: true,
            ),
            gap(20),
          ],
          Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              action(
                'Done',
                Icons.check,
                nav.back,
                tv: d.couch,
                first: s.reviewed,
              ),
              action('Play again', Icons.refresh, s.reset, tv: d.couch),
            ],
          ),
        ],
      ),
    );
  }
}
