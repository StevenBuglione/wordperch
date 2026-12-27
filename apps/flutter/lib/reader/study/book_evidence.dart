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
    String when(String time, Json item) => switch (a.printed(item['chapter'])) {
      final number? => w.studyWhenChapter(time, number),
      null => time,
    };
    Widget trail() {
      final selected = entries[cursor];
      final places = [for (final item in entries) a.printed(item['chapter'])];
      String name(int index) {
        final number = places[index];
        final said = number == null ? w.studyPassage : w.studyChShort(number);
        if (places.where((one) => one == number).length == 1) return said;
        final nth = places.take(index + 1).where((one) => one == number).length;
        return '$said · $nth';
      }

      return group([
        text(w.studyFromYourReading, size, bold: true, color: muted),
        if (!tv &&
            entries.length <= 3 &&
            MediaQuery.textScalerOf(context).scale(16) < 23)
          ReaderSegments<int>(
            values: {for (final (i, _) in entries.indexed) i: name(i)},
            selected: cursor,
            choose: (i) => setState(() => cursor = i),
          )
        else
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final (i, _) in entries.indexed)
                ChoiceChip(
                  label: FitLine(
                    Text(name(i), style: TextStyle(fontSize: size)),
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
          passage(when(w.studyEarlier, entries.first), entries.first),
          passage(when(w.studyLater, entries.last), entries.last),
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
        final label = switch (a.printed(moment['chapter'])) {
          final number? => w.studyRecallPassage(number),
          null => w.studyPassage,
        };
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
              trailing: switch (a.printed(item['chapter'])) {
                final number? => text(
                  w.studyChShort(number),
                  size,
                  color: muted,
                ),
                null => null,
              },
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
    final chapters = answer.chapters
        .where((chapter) => answer.printed(chapter) != null)
        .toList();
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
