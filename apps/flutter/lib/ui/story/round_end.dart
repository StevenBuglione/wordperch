import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../../domain/story_question.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'balanced.dart';
import 'bits.dart';
import 'doors.dart';
import 'look.dart';
import 'thread.dart';

class RoundEnd extends StatelessWidget {
  const RoundEnd({
    required this.book,
    required this.questions,
    required this.missed,
    required this.remind,
    required this.doors,
    super.key,
  });
  final StoryBook book;
  final List<StoryQuestion> questions;
  final Set<String> missed;
  final VoidCallback remind;
  final StoryDoors doors;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), safe = MediaQuery.paddingOf(context);
    final again = questions.where((q) => missed.contains(q.id)).toList();
    final title = again.isEmpty
        ? look.words.allStayed
        : again.length * 2 < questions.length
        ? look.words.someStayed
        : look.words.fewStayed;
    final first = questions.fold(
      book.since,
      (least, q) => q.chapter < least ? q.chapter : least,
    );
    return StoryGround(
      lean: .9,
      child: Stack(
        children: [
          SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              24,
              again.isEmpty
                  ? MediaQuery.sizeOf(context).height * .34
                  : safe.top + 78,
              24,
              safe.bottom + 150,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Balanced(title, _title(look)),
                const SizedBox(height: 22),
                StoryThread(
                  book: book,
                  from: first,
                  numbers: true,
                  dots: [
                    for (final q in questions)
                      (
                        chapter: q.chapter,
                        at: q.at,
                        kind: missed.contains(q.id)
                            ? DotKind.again
                            : DotKind.stayed,
                        label: q.prompt,
                      ),
                  ],
                ),
                if (again.isNotEmpty) ...[
                  const SizedBox(height: 26),
                  Text(
                    look.words.again,
                    style: type(
                      20,
                      weight: FontWeight.w700,
                      color: look.ink,
                      tracking: -.45,
                    ),
                  ),
                  const SizedBox(height: 12),
                  for (final q in again.take(3))
                    Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: _Again(q, doors),
                    ),
                ],
              ],
            ),
          ),
          Positioned(
            top: safe.top + 8,
            left: 20,
            child: StoryRound(Icons.close, look.words.close, doors.close),
          ),
          Positioned(
            left: 20,
            right: 20,
            bottom: safe.bottom + 6,
            child: Column(
              spacing: 10,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (again.isNotEmpty)
                  StoryPill(
                    look.words.remind(again.length),
                    remind,
                    quiet: true,
                    glass: true,
                  ),
                StoryPill(look.words.keepReading, doors.read),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Again extends StatelessWidget {
  const _Again(this.q, this.doors);
  final StoryQuestion q;
  final StoryDoors doors;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Press(
      '${q.about.isEmpty ? q.note : q.about} ${look.words.chapter(q.chapter)}',
      () => doors.passage(q.chapter, q.at),
      radius: UiCorner.group,
      feel: true,
      Container(
        padding: const EdgeInsets.fromLTRB(20, 16, 14, 16),
        decoration: BoxDecoration(
          color: look.raised,
          borderRadius: BorderRadius.circular(UiCorner.group),
        ),
        child: Row(
          spacing: 10,
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 6,
                children: [
                  Text(
                    q.about.isEmpty ? q.note : q.about,
                    style: type(
                      17,
                      color: look.ink,
                      height: 1.32,
                      tracking: -.25,
                    ),
                  ),
                  Text(
                    look.words.chapter(q.chapter),
                    style: type(14, weight: FontWeight.w500, color: look.quiet),
                  ),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 16, color: look.quiet),
          ],
        ),
      ),
    );
  }
}

TextStyle _title(StoryLook look) => type(
  32,
  optical: true,
  weight: FontWeight.w700,
  color: look.ink,
  height: 1.14,
  tracking: -.85,
);
