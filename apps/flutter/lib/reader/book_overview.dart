import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../kit.dart';
import '../ui/named_line.dart';
import 'again.dart';
import 'book_labels.dart';
import 'book_year.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'device_style.dart';
import 'facts.dart';
import 'front/reading_length.dart';
import 'i18n/language.dart';
import 'reading_time.dart';

extension BookSummary on Details {
  int? get count => switch (book.chapters) {
    final known? when known > 0 && printed == null => known,
    _ => chapters.isEmpty ? null : chapters.length,
  };
  int get annotations => math.max(
    notes.length,
    sections.fold<int>(0, (n, s) => n + (s['notes'] as int? ?? 0)),
  );
  bool get starting =>
      canRead &&
      book.percent <= 0 &&
      sections.any((s) => (s['minutes'] as int? ?? 0) > 0);
  List<String> get writers => (about['writers'] as List? ?? [])
      .whereType<String>()
      .where((s) => s.trim().isNotEmpty)
      .toList();
  List<String> get genres => (about['genres'] as List? ?? [])
      .whereType<String>()
      .where((s) => s.isNotEmpty)
      .toList();
  String? seriesLine(ReaderStrings w, {bool short = false}) {
    final books = (series['books'] as List? ?? []).whereType<Json>().toList();
    final at = books.indexWhere((b) => b['id'] == book.id);
    if (at < 0) return null;
    final number = series['number'] as num? ?? at + 1;
    final label = number.toInt() == number
        ? number.toInt().toString()
        : number.toString();
    return (short ? w.libraryBookInSeriesShort : w.libraryBookInSeries)(
      label,
      books.length,
      series['name'],
    );
  }

  String facts(BuildContext context) {
    final w = context.words;
    final genre = genres.firstOrNull;
    final m = StyleScope.pace(context).minutes(book.words, book.minutes);
    final h = m == null ? 0 : (m + 30) ~/ 60;
    final kind = [
      if (genre != null) genre[0].toUpperCase() + genre.substring(1),
      ?firstYear(context, book),
    ].join(', ');
    if (book.recorded) return kind;
    final length = [
      if (count case final n?) w.libraryChapterCount(n, n),
      if (m != null)
        m < 90
            ? w.libraryBookAboutMinutes(m, m)
            : w.libraryBookAboutHours(h, h),
    ].join(', ');
    return [
      kind,
      length,
    ].where((v) => v.isNotEmpty).map((v) => '$v.').join(' ');
  }
}

class BeforeReading extends StatelessWidget {
  const BeforeReading(this.detail, {this.told = false, super.key});
  final Details detail;
  final bool told;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final pace = StyleScope.pace(context);
    final total =
        pace.minutes(detail.book.words, detail.book.minutes) ??
        detail.sections.fold<int>(0, (n, s) => n + (pace.section(s) ?? 0));
    final chapters = detail.chapters;
    final longest = chapters.fold<int>(
      0,
      (n, s) => math.max(n, pace.section(s) ?? 0),
    );
    String span(int m) => spelledTime(w, m, rounded: true);
    Widget item(String title, String note) => Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          title,
          d.couch
              ? 26
              : d.mobile
              ? 17
              : 16,
          bold: true,
        ),
        gap(2),
        if (note.isNotEmpty)
          text(note, d.couch ? 18 : 12, color: muted, phone: PhoneText.note),
      ],
    );
    final metrics = [
      item(span(total), w.libraryBookAtYourPace),
      if (chapters.isNotEmpty)
        item(
          w.libraryChapterCount(chapters.length, chapters.length),
          longest > 0 ? w.libraryBookLongest(span(longest)) : '',
        ),
    ];
    if (!d.mobile) {
      return Wrap(
        spacing: d.couch ? 48 : 28,
        runSpacing: 10,
        children: [...metrics, item('X-Ray', w.libraryBookSpoilerSafe)],
      );
    }
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: factsPane(context),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!told) ...[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 18,
              children: [for (final metric in metrics) Expanded(child: metric)],
            ),
            gap(12),
          ],
          text(w.libraryBookXraySafe, 15, bold: true),
          gap(2),
          text(w.libraryBookXrayNote, 13, color: muted),
        ],
      ),
    );
  }
}

BoxDecoration factsPane(BuildContext context) => pane(
  radius: 16,
  fill: AccessScope.opaque(context)
      ? Tones.of(context).raised
      : Tones.of(context).ink.withValues(alpha: .06),
);

class FinishedLine extends StatelessWidget {
  const FinishedLine(this.book, {this.centred, super.key});
  final CatalogBook book;
  final bool? centred;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return text(
      finishedOn(context, book.finishedAt),
      d.couch
          ? 24
          : d.mobile
          ? 16
          : 17,
      color: Tones.of(context).coverCaption,
      align: centred ?? !d.sidePanels ? TextAlign.center : TextAlign.start,
      lines: 2,
      phone: PhoneText.body,
    );
  }
}

class BookProgress extends StatelessWidget {
  const BookProgress(this.detail, {super.key});
  final Details detail;
  @override
  Widget build(BuildContext context) {
    final book = detail.book;
    if (book.over) return FinishedLine(book);
    final d = displayOf(context);
    final w = context.words;
    final time =
        (book.chapter ?? book.chapterTitle) == null ||
            book.heard?.percent != null
        ? null
        : StyleScope.pace(context).minutes(book.wordsLeft, book.minutesLeft);
    final label = [
      soFar(context, book),
      if (time != null) keptTogether(context, bookTimeLeft(w, time), 15),
    ].join(', ');
    if (d.panelLayout) {
      return NamedLine(
        shortChapter(w, book.chapterSaid, book.chapterTitle) ?? '',
        line: (chapter) =>
            [if (chapter.isNotEmpty) chapter, label].join('  ·  '),
        17,
        color: Tones.of(context).coverCaption,
        align: d.sidePanels ? TextAlign.start : TextAlign.center,
      );
    }
    return Wrap(
      spacing: 12,
      runSpacing: 6,
      crossAxisAlignment: WrapCrossAlignment.center,
      alignment: d.mobile && !d.short
          ? WrapAlignment.center
          : WrapAlignment.start,
      children: [
        if (book.share != null)
          SizedBox(
            width: d.couch
                ? 220
                : d.mobile
                ? 80
                : 110,
            child: LinearProgressIndicator(
              value: (book.percent / 100).clamp(0, 1),
              color: Tones.of(context).ink,
              backgroundColor: glass,
              borderRadius: BorderRadius.circular(20),
            ),
          ),
        text(
          label,
          d.couch
              ? 24
              : d.mobile && !d.short
              ? 15
              : 13,
          color: Tones.of(context).coverCaption,
        ),
      ],
    );
  }
}
