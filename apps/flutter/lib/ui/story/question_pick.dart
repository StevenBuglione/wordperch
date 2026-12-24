import 'package:material_ui/material_ui.dart';

import '../../domain/story_question.dart';
import '../motion.dart';
import '../press.dart';
import '../typography.dart';
import 'bits.dart';
import 'look.dart';
import 'question_page.dart';

FaceMark markOf(QuestionBody body, String id) => !body.settled
    ? FaceMark.none
    : body.q.answer.contains(id)
    ? FaceMark.right
    : body.given.contains(id)
    ? FaceMark.wrong
    : FaceMark.none;

class VoiceBody extends QuestionBody {
  const VoiceBody(super.at, {super.key});

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          '“${q.line}”',
          style: type(
            q.line.length > 90 ? 27 : 34,
            book: true,
            optical: true,
            color: look.ink,
            height: 1.2,
            tracking: -.6,
          ),
        ),
        const SizedBox(height: 28),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [for (final c in q.choices) Expanded(child: _who(look, c))],
        ),
      ],
    );
  }

  Widget _who(StoryLook look, StoryChoice c) => Builder(
    builder: (context) {
      final person = at.widget.people.where((p) => p.id == c.id).firstOrNull;
      final mark = markOf(this, c.id);
      return AnimatedOpacity(
        duration: motion(context, 260),
        opacity: settled && mark == FaceMark.none ? .4 : 1,
        child: Press(
          c.text,
          () => at.put([c.id]),
          radius: 24,
          Column(
            spacing: 9,
            children: [
              if (person != null) StoryFace(person, size: 84, mark: mark),
              FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  c.text,
                  style: type(
                    15,
                    weight: FontWeight.w500,
                    color: look.ink,
                    height: 1.18,
                    tracking: -.2,
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    },
  );
}

class GapBody extends QuestionBody {
  const GapBody(super.at, {super.key});

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final parts = q.line.split('___');
    final answer = q.choice(q.answer.firstOrNull ?? '')?.text ?? '';
    final style = type(
      q.line.length > 96 ? 27 : 30,
      book: true,
      optical: true,
      color: look.ink,
      height: 1.34,
      tracking: -.45,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text.rich(
          TextSpan(
            style: style,
            children: [
              TextSpan(text: parts.first),
              WidgetSpan(
                alignment: PlaceholderAlignment.baseline,
                baseline: TextBaseline.alphabetic,
                child: _Gap(settled ? answer : '', answer, style),
              ),
              TextSpan(text: parts.last),
            ],
          ),
        ),
        const SizedBox(height: 28),
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [for (final c in q.choices) _tile(look, c)],
        ),
      ],
    );
  }

  Widget _tile(StoryLook look, StoryChoice c) => Builder(
    builder: (context) {
      final mark = markOf(this, c.id);
      final color = switch (mark) {
        FaceMark.right => look.yes,
        FaceMark.wrong => look.no,
        _ => null,
      };
      return AnimatedOpacity(
        duration: motion(context, 260),
        opacity: settled && color == null ? .4 : 1,
        child: Press(
          c.text,
          () => at.put([c.id]),
          AnimatedContainer(
            duration: motion(context, 220),
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
            decoration: BoxDecoration(
              color: color?.withValues(alpha: .2) ?? look.raised,
              borderRadius: BorderRadius.circular(26),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 8,
              children: [
                Text(
                  c.text,
                  style: type(
                    20,
                    book: true,
                    weight: FontWeight.w500,
                    color: look.ink,
                    height: 1.2,
                  ),
                ),
                if (color != null)
                  StoryTick(right: mark == FaceMark.right, size: 20),
              ],
            ),
          ),
        ),
      );
    },
  );
}

class _Gap extends StatelessWidget {
  const _Gap(this.word, this.answer, this.style);
  final String word, answer;
  final TextStyle style;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Container(
      margin: const EdgeInsets.symmetric(horizontal: 2),
      padding: const EdgeInsets.symmetric(horizontal: 4),
      decoration: BoxDecoration(
        border: Border(
          bottom: BorderSide(
            color: word.isEmpty ? look.quiet : look.yes,
            width: 2,
          ),
        ),
      ),
      constraints: const BoxConstraints(minWidth: 104),
      child: AnimatedOpacity(
        duration: motion(context, 320),
        opacity: word.isEmpty ? 0 : 1,
        child: Text(
          word.isEmpty ? '–' : answer,
          textAlign: TextAlign.center,
          style: style.copyWith(color: look.yes, height: 1.12),
        ),
      ),
    );
  }
}
