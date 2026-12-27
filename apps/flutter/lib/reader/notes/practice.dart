import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'placed.dart';

(String, String) recallPrompt(NoteFacts n, String fallback) {
  final entry = n.entry;
  if (entry.format != EntryFormat.note) {
    return (readingCopy(entry.front), readingCopy(entry.back));
  }
  final line = n.headline.trim(), quote = n.quote.trim();
  if (quote.isNotEmpty && quote != line) return (line, quote);
  Match? gap;
  for (final m in RegExp(r'[\p{L}\p{N}]{3,}', unicode: true).allMatches(line)) {
    if (gap == null || m[0]!.length > gap[0]!.length) gap = m;
  }
  return (
    gap == null ? fallback : line.replaceRange(gap.start, gap.end, '_____'),
    line,
  );
}

class PracticeNotes extends StatefulWidget {
  const PracticeNotes(this.entries, {super.key});
  final List<Json> entries;
  @override
  State<PracticeNotes> createState() => _Round();
}

class _Round extends State<PracticeNotes> {
  late final queue = List.of(widget.entries);
  bool revealed = false;
  void advance(bool again) => setState(() {
    final first = queue.removeAt(0);
    if (again) queue.add(first);
    revealed = false;
  });
  @override
  Widget build(BuildContext context) {
    final w = context.words, tv = displayOf(context).couch;
    final size = widget.entries.length, step = size - queue.length + 1;
    if (queue.isEmpty) {
      return Subpage.flowing(
        (w) => w.notesReview,
        (context) => Center(
          child: SingleChildScrollView(
            padding: flowInsets(
              context,
              EdgeInsets.all(onPhone(context, UiEdge.page, 24)),
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              spacing: 16,
              children: [
                text(w.notesReviewComplete, tv ? 42 : 28, bold: true),
                text(
                  w.notesReviewRevisited(size, size),
                  tv ? 27 : 17,
                  color: muted,
                ),
                action(
                  w.commonDone,
                  Icons.check,
                  () => Navigator.pop(context),
                  tv: tv,
                  primary: true,
                  first: tv,
                ),
              ],
            ),
          ),
        ),
      );
    }
    final card = NoteFacts(queue.first);
    final (prompt, answer) = recallPrompt(card, w.notesRecallFallback);
    final reveal = card.entry.format != EntryFormat.note
        ? w.notesRevealAnswer
        : prompt.contains('_____')
        ? w.notesRevealWord
        : w.notesRevealPassage;
    return Subpage.flowing(
      (w) => w.notesReview,
      (context) => Center(
        child: SingleChildScrollView(
          key: ValueKey((card.id, step)),
          padding: flowInsets(
            context,
            EdgeInsets.all(onPhone(context, UiEdge.page, 24)),
          ),
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: tv ? 1120 : 730),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 22,
              children: [
                text(
                  w.notesReviewProgress(step, size),
                  tv ? 22 : 15,
                  color: muted,
                ),
                LinearProgressIndicator(value: step / size),
                text(
                  [
                    card.book,
                    if (card.location.isNotEmpty) card.placeIn(context.words),
                  ].join('  ·  '),
                  tv ? 26 : 17,
                  bold: true,
                ),
                text(
                  prompt,
                  tv ? 40 : 27,
                  label: true,
                  height: 1.32,
                  phone: PhoneText.title,
                  heading: true,
                ),
                if (!revealed)
                  Align(
                    alignment: Alignment.centerLeft,
                    child: action(
                      reveal,
                      Icons.visibility_outlined,
                      () => setState(() => revealed = true),
                      tv: tv,
                      primary: true,
                      first: tv,
                    ),
                  )
                else ...[
                  Semantics(
                    liveRegion: true,
                    child: text(
                      answer,
                      tv ? 33 : 22,
                      color: muted,
                      label: true,
                      weight: FontWeight.w400,
                      height: 1.4,
                      phone: PhoneText.lead,
                    ),
                  ),
                  Wrap(
                    spacing: 12,
                    runSpacing: 12,
                    children: [
                      action(
                        w.notesGotIt,
                        Icons.check,
                        () => advance(false),
                        tv: tv,
                        primary: true,
                        first: tv,
                      ),
                      action(
                        w.notesAgain,
                        Icons.refresh,
                        () => advance(true),
                        tv: tv,
                      ),
                      action(
                        w.notesOpenNote,
                        Icons.menu_book_outlined,
                        () => Navigator.pop(context, card.note),
                        tv: tv,
                      ),
                    ],
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
