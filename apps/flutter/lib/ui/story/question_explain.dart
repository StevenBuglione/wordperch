import 'package:material_ui/material_ui.dart';

import '../../domain/story_question.dart';
import '../press.dart';
import '../tokens.dart';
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
      return _Answer(() => at.put([for (final c in q.choices.take(1)) c.id]));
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

class _Answer extends StatefulWidget {
  const _Answer(this.done);
  final VoidCallback done;

  @override
  State<_Answer> createState() => _AnswerState();
}

class _AnswerState extends State<_Answer> {
  final said = TextEditingController();
  bool typing = false;

  @override
  void dispose() {
    said.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return typing ? _field(look) : _spoken(look);
  }

  Widget _spoken(StoryLook look) => Padding(
    padding: const EdgeInsets.only(top: 90),
    child: Column(
      children: [
        Press(
          look.words.speak,
          widget.done,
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
        const SizedBox(height: 18),
        Text(
          look.words.speak,
          style: type(17, color: look.quiet, tracking: -.25),
        ),
        const SizedBox(height: 14),
        Press(
          look.words.typeInstead,
          () => setState(() => typing = true),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
            child: Text(
              look.words.typeInstead,
              style: type(
                16,
                weight: FontWeight.w600,
                color: look.ink,
                tracking: -.2,
              ),
            ),
          ),
        ),
      ],
    ),
  );

  Widget _field(StoryLook look) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 14,
    children: [
      Container(
        padding: const EdgeInsets.fromLTRB(18, 16, 18, 16),
        decoration: BoxDecoration(
          color: look.raised,
          borderRadius: BorderRadius.circular(UiCorner.group),
        ),
        child: TextField(
          controller: said,
          autofocus: true,
          minLines: 3,
          maxLines: 7,
          cursorColor: look.ink,
          style: type(18, color: look.ink, height: 1.35, tracking: -.3),
          decoration: InputDecoration.collapsed(
            hintText: look.words.writeHere,
            hintStyle: type(18, color: look.quiet, height: 1.35),
          ),
        ),
      ),
      ValueListenableBuilder(
        valueListenable: said,
        builder: (context, value, _) => value.text.trim().isEmpty
            ? const SizedBox(width: double.infinity)
            : StoryPill(look.words.check, widget.done),
      ),
    ],
  );
}
