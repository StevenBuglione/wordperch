import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/book_answer.dart';
import '../../kit.dart';
import '../../ui/reader_segments.dart';
import '../../ui/whole_label.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'layout.dart';

class BookEvidence extends StatefulWidget {
  const BookEvidence(
    this.answer,
    this.kind,
    this.read, {
    this.latest = false,
    this.reveal,
    super.key,
  });
  final BookAnswer answer;
  final AnswerBlock kind;
  final ValueChanged<Json> read;
  final VoidCallback? reveal;
  final bool latest;
  @override
  State<BookEvidence> createState() => _BookEvidenceState();
}

class _BookEvidenceState extends State<BookEvidence> {
  late int cursor = widget.latest ? widget.answer.ordered.length - 1 : 0;
  bool practice = false, revealed = false;

  @override
  Widget build(BuildContext context) {
    final a = widget.answer;
    final entries = a.ordered;
    if (entries.isEmpty) return const SizedBox.shrink();
    final w = context.words;
    final tv = displayOf(context).couch;
    final size = tv ? 26.0 : 17.0;
    final gapSize = tv ? 18.0 : 12.0;
    Widget group(List<Widget> children) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: gapSize,
      children: children,
    );
    Widget passage(String label, Json source) => group([
      text(label, size, color: muted, bold: true),
      text(
        source['quote'] as String,
        tv ? 32 : 21,
        book: true,
        height: 1.4,
        phone: PhoneText.lead,
      ),
      action(
        w.studyReadPassage,
        Icons.menu_book,
        () => widget.read(source),
        tv: tv,
      ),
    ]);
    Widget trail() {
      final selected = entries[cursor];
      final counts = <int, int>{};
      for (final item in entries) {
        final n = item['chapter'] as int;
        counts[n] = (counts[n] ?? 0) + 1;
      }
      final indices = <int, int>{};
      String name(int ch) {
        if (counts[ch] == 1) return w.studyChShort(ch);
        final n = indices[ch] = (indices[ch] ?? 0) + 1;
        return '${w.studyChShort(ch)} · $n';
      }

      return group([
        text(w.studyFromYourReading, size, bold: true, color: muted),
        if (!tv &&
            entries.length <= 3 &&
            MediaQuery.textScalerOf(context).scale(16) < 23)
          ReaderSegments<int>(
            values: {
              for (final (i, item) in entries.indexed)
                i: name(item['chapter'] as int),
            },
            selected: cursor,
            choose: (i) => setState(() => cursor = i),
          )
        else
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final (i, item) in entries.indexed)
                ChoiceChip(
                  label: FitLine(
                    Text(
                      name(item['chapter'] as int),
                      style: TextStyle(fontSize: size),
                    ),
                  ),
                  selected: i == cursor,
                  onSelected: (_) => setState(() => cursor = i),
                ),
            ],
          ),
        text(
          selected['quote'] as String,
          tv ? 32 : 22,
          book: true,
          height: 1.4,
          phone: PhoneText.lead,
        ),
        action(
          w.studyReadPassage,
          Icons.menu_book,
          () => widget.read(selected),
          tv: tv,
        ),
      ]);
    }

    switch (widget.kind) {
      case AnswerBlock.trail:
        return trail();
      case AnswerBlock.compare:
        return StudyColumns(
          passage(
            w.studyWhenChapter(w.studyEarlier, entries.first['chapter']),
            entries.first,
          ),
          passage(
            w.studyWhenChapter(w.studyLater, entries.last['chapter']),
            entries.last,
          ),
        );
      case AnswerBlock.practice:
        final quote = a.moments.last['quote'] as String;
        final prompt = missingWord(quote);
        if (prompt == null) return const SizedBox.shrink();
        if (!practice) {
          return action(
            w.studyPracticePassage,
            Icons.school_outlined,
            () => setState(() => practice = true),
            tv: tv,
          );
        }
        return group([
          text(w.studyFillMissingWord, size, bold: true, color: muted),
          text(
            revealed ? quote : prompt,
            tv ? 32 : 21,
            book: true,
            height: 1.4,
            phone: PhoneText.lead,
          ),
          action(
            revealed ? w.commonTryAgain : w.studyRevealWord,
            null,
            () => setState(() => revealed = !revealed),
            tv: tv,
          ),
        ]);
      case AnswerBlock.recall:
        final moment = a.moments.first;
        final label = w.studyRecallPassage(moment['chapter']);
        if (widget.reveal == null) return passage(label, moment);
        return group([
          text(label, size, bold: true),
          action(w.studyRevealPassage, null, widget.reveal!, tv: tv),
        ]);
      case AnswerBlock.sources:
        if (widget.latest) return trail();
        return group([
          text(
            a.momentsLabel ?? w.studyMomentsSoFar,
            size,
            color: muted,
            bold: true,
          ),
          for (final item in a.moments)
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: text((item['label'] ?? item['quote']) as String, size),
              trailing: text(
                w.studyChShort(item['chapter']),
                size,
                color: muted,
              ),
              onTap: () => widget.read(item),
            ),
        ]);
      case AnswerBlock.summary:
        return const SizedBox.shrink();
    }
  }
}

class BookFacts extends StatelessWidget {
  const BookFacts(this.answer, {super.key});
  final BookAnswer answer;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final size = tv ? 26.0 : 16.0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 10,
      children: [
        if (answer.subtitle case final s?) text(s, size, bold: true),
        for (final line in answer.lines) text(line, size, height: 1.45),
        if (answer.because case final why?)
          text(
            why,
            tv ? 26 : 17,
            color: muted,
            book: !displayOf(context).mobile,
            height: 1.45,
          ),
        if (!answer.written && answer.facts.isEmpty)
          text(context.words.studyAskBookWords, tv ? 20 : 13, color: muted),
      ],
    );
  }
}

class BookSources extends StatelessWidget {
  const BookSources(this.answer, {super.key});
  final BookAnswer answer;
  @override
  Widget build(BuildContext context) {
    final chapters = answer.chapters;
    if (chapters.isEmpty) return const SizedBox.shrink();
    final w = context.words;
    final from = (answer.usedNote
        ? w.studyFromChaptersNote
        : w.studyFromChapters)(chapters.length, chapters.join(', '));
    return text(
      answer.written ? w.studyAiAnswerFrom(from) : from,
      displayOf(context).couch ? 20 : 13,
      color: muted,
    );
  }
}
