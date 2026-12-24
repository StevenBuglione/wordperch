import 'package:material_ui/material_ui.dart';

import '../../domain/story_question.dart';
import '../press.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'bits.dart';
import 'look.dart';
import 'question_page.dart';

class ExplainBody extends QuestionBody {
  const ExplainBody(super.at, {super.key});

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    if (!settled) {
      return Padding(
        padding: const EdgeInsets.only(top: 90),
        child: Column(
          spacing: 18,
          children: [
            Press(
              look.words.speak,
              () => at.put([for (final c in q.choices.take(1)) c.id]),
              Container(
                width: 112,
                height: 112,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: look.button,
                ),
                child: Center(
                  child: WpGlyph(Icons.mic, size: 46, color: look.onButton),
                ),
              ),
            ),
            Text(
              look.words.speak,
              style: type(17, color: look.quiet, tracking: -.25),
            ),
          ],
        ),
      );
    }
    final said = q.choices.where((c) => given.contains(c.id)).toList();
    final left = q.choices.where((c) => !given.contains(c.id)).toList();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (said.isNotEmpty) _part(look, look.words.said, said, covered: true),
        if (said.isNotEmpty && left.isNotEmpty) const SizedBox(height: 24),
        if (left.isNotEmpty) _part(look, look.words.missed, left),
      ],
    );
  }

  Widget _part(
    StoryLook look,
    String title,
    List<StoryChoice> points, {
    bool covered = false,
  }) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 11,
    children: [
      Text(
        title,
        style: type(15, weight: FontWeight.w600, color: look.quiet),
      ),
      for (final point in points)
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 12,
          children: [
            if (covered)
              const StoryTick(right: true, size: 23)
            else
              Container(
                width: 23,
                height: 23,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  border: Border.all(color: look.no, width: 2.2),
                ),
              ),
            Expanded(
              child: Text(
                point.text,
                style: type(18, color: look.ink, height: 1.28, tracking: -.3),
              ),
            ),
          ],
        ),
    ],
  );
}
