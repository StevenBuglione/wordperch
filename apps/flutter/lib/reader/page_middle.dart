import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'book_pages.dart';
import 'components.dart';
import 'corners/capsule.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

export 'page_scrubber.dart' show PageScrubber;

class PagesLeft extends StatelessWidget {
  const PagesLeft(this.r, {super.key});
  final ReadingSession r;

  static String label(ReaderStrings words, BookPages pages, int left) =>
      switch (left) {
        _ when !pages.chapterCounted => words.readerPagesLeftAbout(
          left < 2 ? 2 : left,
        ),
        0 => words.readerPageLast,
        1 => words.readerPageLeft,
        _ => words.readerPagesLeft(left),
      };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.numbered,
    builder: (context, _) => switch (r.numbered.leftInChapter) {
      _ when r.numbered.ending => const SizedBox.shrink(),
      final int left => QuietCapsule(label(context.words, r.numbered, left)),
      null => const SizedBox.shrink(),
    },
  );
}

class PagePlace extends StatelessWidget {
  const PagePlace(this.r, {super.key});
  final ReadingSession r;

  Future<void> _back(BuildContext context) async {
    try {
      await r.numbered.goBack();
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.numbered,
    builder: (context, _) {
      final pages = r.numbered, words = context.words;
      final numbers = pages.numbers, number = pages.number;
      if (numbers == null || number == null || pages.ending) {
        return const SizedBox.shrink();
      }
      if (pages.cameFrom case final from?) {
        return QuietCapsule(
          words.readerPageBack(numbers.numberOf(from)),
          tap: () => unawaited(_back(context)),
        );
      }
      return QuietCapsule(
        numbers.exact
            ? words.readerPagePlace(number, numbers.shownTotal)
            : words.readerPageAbout(number, numbers.shownTotal),
        tap: pages.scrub,
      );
    },
  );
}
