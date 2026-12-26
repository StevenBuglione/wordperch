import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../domain/test_me.dart';
import '../domain/wire_values.dart';
import '../kit.dart';
import 'chapter_name.dart';
import 'chapter_reading.dart';
import 'components.dart';
import 'debrief.dart';
import 'display_options.dart';
import 'finished_book.dart';
import 'i18n/language.dart';
import 'kept_place.dart';
import 'library_session.dart';
import 'reading_session.dart';
import 'test_me/open.dart';

class ChapterEnd extends StatefulWidget {
  const ChapterEnd(
    this.session,
    this.book,
    this.reader, {
    this.closing = false,
    super.key,
  });
  final bool closing;
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession reader;
  @override
  State<ChapterEnd> createState() => _ChapterEnd();
}

class _ChapterEnd extends State<ChapterEnd> {
  bool busy = false;
  TestRound? test;

  @override
  void initState() {
    super.initState();
    if (!widget.closing) unawaited(_tests());
  }

  Future<void> _tests() async {
    final found = await testRoundFor(widget.session, widget.book);
    if (mounted && found != null) setState(() => test = found);
  }

  Future<void> _test(TestRound round) async {
    final r = widget.reader;
    final left = await openTestMe(
      context,
      widget.session,
      widget.book,
      round,
      reads: true,
    );
    final line = left?.line;
    if (line == null || !mounted) return;
    await readAt(context, r, (line.href, line.start));
  }

  Future<void> finish() async {
    if (busy) return;
    setState(() => busy = true);
    final r = widget.reader, where = widget.reader.section;
    try {
      try {
        await r.complete('page');
      } on ApiFailure catch (e) {
        if (mounted) {
          toast(
            context,
            e.code == 'chapter_not_read'
                ? context.words.clientPartOfThisChapterHasnTBeen
                : humanError(e),
          );
        }
      }
      if (!mounted ||
          where != r.section ||
          ModalRoute.of(context)?.isCurrent != true) {
        return;
      }
      final last = where + 1 == r.edition.chapters.length;
      if (last) {
        r.seek(r.text.length);
      } else {
        await r.load(where + 1, 0);
      }
      final ok = await r.save();
      if (!mounted) return;
      if (!ok) {
        toast(context, context.words.clientYourPlaceChangedOnAnotherDevice);
        return;
      }
      if (last && ModalRoute.of(context)?.isCurrent == true) {
        await finishBook(context, widget.session, widget.book);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> _finishBook() async {
    if (busy) return;
    setState(() => busy = true);
    await finishReading(context, widget.session, widget.book, widget.reader);
    if (mounted) setState(() => busy = false);
  }

  Widget _theEnd(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 26),
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          header: true,
          child: text(
            context.words.focusTurnEnd,
            20,
            color: pageInk(context, widget.reader),
            book: true,
            align: TextAlign.center,
          ),
        ),
        gap(16),
        _finishButton(context),
      ],
    ),
  );

  Widget _finishButton(BuildContext context) {
    final name = context.words.readerFinishBook;
    final (:background, :ink) = PageTone.of(
      context,
      widget.reader,
    ).palette(context);
    final outlined = MediaQuery.highContrastOf(context);
    return Press(
      name,
      _finishBook,
      feel: true,
      Container(
        constraints: const BoxConstraints(minHeight: UiSize.action),
        padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 8),
        decoration: pane(
          fill: Color.alphaBlend(ink.withValues(alpha: .1), background),
          line: outlined ? ink : null,
        ),
        child: Center(
          widthFactor: 1,
          heightFactor: 1,
          child: text(
            name,
            16,
            color: ink,
            weight: FontWeight.w500,
            phone: PhoneText.body,
            align: TextAlign.center,
            lines: 2,
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.reader;
    if (widget.closing) return _theEnd(context);
    final href = r.edition.chapters[r.section], goesOn = r.chapterGoesOn;
    final number = goesOn || r.chapter(href) == null ? null : r.closing;
    final name = chapterShort(context.words, r, (r.section, r.text.length));
    final done = r.completed.contains(href),
        last = r.section + 1 == r.edition.chapters.length;
    final label = number == null
        ? (last ? 'Finish' : 'Continue')
        : done
        ? (last ? 'Finish the book' : 'Next chapter')
        : 'Complete chapter';
    final ink = pageInk(context, r);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 26),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (!goesOn)
            Semantics(
              header: true,
              child: text(
                number == null
                    ? context.words.readerChapterEndOfSection
                    : 'End of $name',
                20,
                color: ink,
                book: true,
                align: TextAlign.center,
                lines: 2,
              ),
            ),
          if (done && number != null) ...[
            gap(10),
            text(
              context.words.readerChapterCompleted,
              15,
              color: ink,
              lines: 2,
            ),
          ],
          gap(16),
          if (busy)
            const CircularProgressIndicator.adaptive()
          else
            Wrap(
              spacing: 12,
              runSpacing: 10,
              alignment: WrapAlignment.center,
              children: [
                action(
                  label,
                  done || number == null ? null : Icons.check,
                  finish,
                  primary: true,
                ),
                if (number != null && widget.session.reader.canAsk)
                  action(
                    context.words.readerChapterLookBack,
                    null,
                    () => lookBack(
                      context,
                      widget.session,
                      widget.book,
                      r,
                      number,
                    ),
                    tint: ink,
                  ),
                if (test case final round? when number != null)
                  action(
                    context.words.testMe,
                    null,
                    () => unawaited(_test(round)),
                    tint: ink,
                  ),
              ],
            ),
        ],
      ),
    );
  }
}

Future<void> finishReading(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  ReadingSession r,
) async {
  unawaited(r.complete('page', automatic: true));
  await keepPlace(context, r);
  if (!context.mounted || ModalRoute.of(context)?.isCurrent != true) return;
  await finishBook(context, session, book);
}

typedef ReviewEnd = ({(String, int)? passage});

Future<ReviewEnd?> showReview(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  int number,
) => showPage<ReviewEnd>(
  context,
  Builder(
    builder: (c) => Debrief(
      session,
      book,
      number,
      (href, offset) => Navigator.pop(c, (passage: (href, offset))),
      keep: () => Navigator.pop(c, (passage: null)),
    ),
  ),
  location: ReaderLocation(['debrief', book.id, '$number'], 'Chapter $number'),
);

Future<bool> hasReview(LibrarySession session, CatalogBook book, int number) =>
    session.browse
        .debrief(book.id, number)
        .then((found) => items(found, 'moments').isNotEmpty)
        .onError<Object>((_, _) => false);

Future<void> lookBack(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  ReadingSession r,
  int number,
) async {
  final end = await showReview(context, session, book, number);
  final target = end?.passage;
  if (!context.mounted || target == null) return;
  await readAt(context, r, target);
}

Future<void> readAt(
  BuildContext context,
  ReadingSession r,
  (String, int) target,
) async {
  try {
    final index = r.edition.chapters.indexOf(target.$1);
    if (index >= 0) await r.load(index, target.$2);
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
