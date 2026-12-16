import '../i18n/language.dart';
import '../../domain/study_shortcuts.dart';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../components.dart';
import '../library_session.dart';
import 'layout.dart';
import 'surface.dart';

/// Leave the editor mounted, including its undo stack and unsaved draft.
/// Only the persisted note id is used by the Explain tab.
class NoteTabs extends StatefulWidget {
  const NoteTabs(this.session, this.item, this.child, {super.key});
  final LibrarySession session;
  final Json item;
  final Widget child;
  @override
  State<NoteTabs> createState() => _NoteTabsState();
}

class _NoteTabsState extends State<NoteTabs> {
  String tab = 'Note';
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final n = widget.item;
    final book = n['bookId'] as String?;
    final allowed =
        widget.session.reader.canAsk &&
        !widget.session.offline &&
        book != null &&
        placedPassage(n) &&
        n['placement'] != 'review';
    final active = !allowed && tab == 'Explain' ? 'Note' : tab;
    void choose(String name) {
      FocusManager.instance.primaryFocus?.unfocus();
      setState(() => tab = name);
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: EdgeInsets.fromLTRB(tv ? 38 : 16, 8, tv ? 38 : 16, 6),
          child: SegmentedButton<String>(
            showSelectedIcon: false,
            style: SegmentedButton.styleFrom(
              textStyle: TextStyle(fontSize: tv ? 23 : 15),
              padding: EdgeInsets.symmetric(
                vertical: tv ? 20 : 10,
                horizontal: 4,
              ),
            ),
            segments: [
              for (final name in ['Note', if (allowed) 'Explain', 'Practice'])
                ButtonSegment(value: name, label: Text(name)),
            ],
            selected: {active},
            onSelectionChanged: (v) => choose(v.single),
          ),
        ),
        Expanded(
          child: Stack(
            fit: StackFit.expand,
            children: [
              Offstage(
                offstage: active != 'Note',
                child: ExcludeFocus(
                  excluding: active != 'Note',
                  child: widget.child,
                ),
              ),
              if (active == 'Practice') _Practice(n),
              if (active == 'Explain')
                StudySurface(
                  widget.session,
                  book!,
                  n['bookTitle'] as String,
                  {'mode': 'explain', 'noteId': n['id']},
                  note: n,
                  key: ValueKey((n['id'], n['revision'])),
                  onClose: () => choose('Note'),
                ),
            ],
          ),
        ),
      ],
    );
  }
}

(String, String) recallPrompt(Json item) {
  final entry = StudyEntry.parse(item['body'] as String? ?? '');
  if (entry.format != EntryFormat.note) {
    return (entry.front.trim(), entry.back.trim());
  }
  final quote = (item['quote'] as String? ?? '').trim();
  final line = entry.front.trim().split('\n').first.trim();
  final headline = line.isNotEmpty
      ? line
      : quote.isNotEmpty
      ? quote
      : item['title'] as String? ?? '';
  if (quote.isNotEmpty && quote != headline) return (headline, quote);
  Match? best;
  for (final m in RegExp(
    r'[\p{L}\p{N}]{3,}',
    unicode: true,
  ).allMatches(headline)) {
    if (best == null || m.end - m.start > best.end - best.start) best = m;
  }
  return (
    best == null
        ? 'What did you save here?'
        : headline.replaceRange(best.start, best.end, '_____'),
    headline,
  );
}

class _Practice extends StatefulWidget {
  const _Practice(this.item);
  final Json item;
  @override
  State<_Practice> createState() => _PracticeState();
}

class _PracticeState extends State<_Practice> {
  bool reveal = false;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final (prompt, answer) = recallPrompt(widget.item);
    return Center(
      child: SingleChildScrollView(
        padding: EdgeInsets.all(tv ? 42 : 22),
        child: StudyMotion(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                prompt.contains('_____')
                    ? context.words.studyFillMissingWord
                    : context.words.notesFromMemory,
                tv ? 24 : 16,
                color: muted,
              ),
              gap(14),
              Semantics(
                header: true,
                child: text(prompt, tv ? 38 : 25, book: true, height: 1.32),
              ),
              if (reveal) ...[
                gap(20),
                Container(
                  padding: const EdgeInsets.all(18),
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(20),
                    color: Tones.of(context).surface(context),
                  ),
                  child: Semantics(
                    liveRegion: true,
                    child: text(answer, tv ? 32 : 21, book: true, height: 1.42),
                  ),
                ),
              ],
              gap(22),
              action(
                reveal
                    ? context.words.commonTryAgain
                    : context.words.studyRevealAnswer,
                reveal ? Icons.refresh : Icons.visibility_outlined,
                () => setState(() => reveal = !reveal),
                primary: true,
                first: tv,
                tv: tv,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
