import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/reading_pace.dart';
import '../domain/study_entry.dart';
import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/spoken_turn.dart';
import '../ui/worded_end.dart';
import 'artwork.dart';
import 'components.dart';
import 'device_style.dart';
import 'finished_parts.dart';
import 'front/couch/finished.dart';
import 'front/couch/going_on.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'reading_time.dart';

Future<void> finishBook(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
) async {
  await showPage<void>(
    context,
    FinishedBook(session, book.id, mark: true),
    location: ReaderLocation(['finished', book.id], book.title),
  );
}

class FinishedBook extends StatefulWidget {
  const FinishedBook(this.session, this.id, {super.key, this.mark = false});
  final LibrarySession session;
  final String id;
  final bool mark;
  @override
  State<FinishedBook> createState() => _FinishedBook();
}

class _FinishedBook extends State<FinishedBook> {
  late Future<Json> result = widget.session.catalog.details(widget.id);
  String? rating;
  bool busy = true, later = false;
  Retold? messageSaid;
  String? get message => messageSaid?.call(shownWords);
  @override
  void initState() {
    super.initState();
    unawaited(marks(finish: widget.mark));
  }

  Future<void> marks({bool finish = false, String? choice}) async {
    final remote = widget.session.browse;
    messageSaid = null;
    try {
      if (finish && !await widget.session.finish(widget.id, over: true)) {
        later = true;
        if (mounted) messageSaid = (w) => w.libraryFinishedLater;
        return;
      }
      final values = choice != null
          ? await remote.change(
              widget.id,
              'rating',
              choice == rating ? '' : choice,
            )
          : await remote.marks(widget.id);
      rating = values['rating'] as String?;
      if (finish || choice != null) widget.session.refresh();
    } on Object catch (e) {
      if (!mounted) return;
      messageSaid = (words) => finish
          ? words.libraryFinishedMarkFailed(humanError(e))
          : choice != null
          ? words.libraryFinishedRatingFailed(humanError(e))
          : humanError(e);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  void again() {
    setState(() {
      result = widget.session.catalog.details(widget.id)..ignore();
      busy = true;
    });
    unawaited(marks());
  }

  Future<void> _goOnTo(CatalogBook next, {required CatalogBook from}) async {
    final session = widget.session;
    final way = await wayFinishedIn(session, from);
    final CatalogBook book;
    try {
      book = await session.catalog.book(next.id);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
      return;
    }
    if (mounted) session.readNext?.call(book, way);
  }

  void visit(ReaderLocation location, {bool root = false}) {
    final go = ReaderNavigation.of(context)?.visit;
    if (go == null) return;
    if (root) Navigator.of(context).popUntil((r) => r.isFirst);
    unawaited(go(location));
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: Pending(
      result,
      (raw) {
        final details = Details.fromJson(raw), book = details.book;
        final d = displayOf(context);
        if (d.couch) {
          return CouchFinished(
            widget.session,
            details,
            today: widget.mark,
            rating: rating,
            busy: busy,
            trouble: message,
            rate: (choice) {
              setState(() => busy = true);
              unawaited(marks(choice: choice));
            },
            start: (next) => unawaited(_goOnTo(next, from: book)),
          );
        }
        final series = booksIn(details.series, 'books');
        final next = series
            .skip(series.indexWhere((b) => b.id == widget.id) + 1)
            .where((b) => b.status != 'finished')
            .firstOrNull;
        final kept = details.notes.where((n) => n['kind'] != 'study').toList()
          ..sort(
            (a, b) => ((b['createdAt'] as int?) ?? 0).compareTo(
              (a['createdAt'] as int?) ?? 0,
            ),
          );
        final stats = summary(details, StyleScope.pace(context));
        final bodySize = onPhone(context, 17, 16);
        return BookLight(
          widget.session,
          book,
          SafeArea(
            top: !d.mobile,
            bottom: !d.mobile,
            child: Stack(
              children: [
                Positioned.fill(
                  child: SpokenTurn(
                    1,
                    child: ClearTop(
                      enabled: d.mobile,
                      clock: MediaQuery.paddingOf(context).top,
                      child: SingleChildScrollView(
                        padding:
                            EdgeInsets.symmetric(
                              horizontal: d.mobile ? 20 : 40,
                              vertical: 52,
                            ) +
                            (d.mobile
                                ? MediaQuery.paddingOf(
                                    context,
                                  ).copyWith(left: 0, right: 0)
                                : EdgeInsets.zero),
                        child: Center(
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 700),
                            child: Column(
                              children: [
                                if (!d.short) ...[
                                  BookCover(
                                    widget.session,
                                    book,
                                    d.mobile ? 115 : 146,
                                    cut: CoverCut.whole,
                                  ),
                                  gap(20),
                                ],
                                Semantics(
                                  header: true,
                                  child: text(
                                    context.words.settingsFinished,
                                    20,
                                    bold: true,
                                  ),
                                ),
                                gap(8),
                                text(
                                  book.title,
                                  d.mobile ? 28 : 38,
                                  book: !d.mobile,
                                  weight: d.mobile ? FontWeight.w700 : null,
                                  tracking: d.mobile ? -.85 : 0,
                                  lines: 3,
                                  align: TextAlign.center,
                                  heading: true,
                                ),
                                if (book.author != null)
                                  text(
                                    book.author!,
                                    bodySize,
                                    lines: 2,
                                    align: TextAlign.center,
                                  ),
                                if (stats.isNotEmpty) ...[
                                  gap(8),
                                  text(
                                    stats,
                                    bodySize,
                                    lines: stacksRows(context) ? 5 : 3,
                                    align: TextAlign.center,
                                    color: muted,
                                  ),
                                ],
                                if (kept.isNotEmpty && !d.short)
                                  _Kept(kept.first),
                                gap(22),
                                text(
                                  context.words.libraryFinishedHowWasIt,
                                  bodySize,
                                  align: TextAlign.center,
                                ),
                                gap(8),
                                RatingChoices(
                                  rating,
                                  (choice) {
                                    setState(() => busy = true);
                                    unawaited(marks(choice: choice));
                                  },
                                  size: bodySize,
                                  busy: busy,
                                ),
                                if (message != null)
                                  Semantics(
                                    liveRegion: true,
                                    child: Text(
                                      message!,
                                      textAlign: TextAlign.center,
                                    ),
                                  ),
                                if (next != null) ...[
                                  gap(18),
                                  ListTile(
                                    leading: BookCover(
                                      widget.session,
                                      next,
                                      54,
                                    ),
                                    title: Text(
                                      next.title,
                                      style: TextStyle(
                                        fontSize: bodySize,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                    subtitle: Text(
                                      switch (details.series['name']) {
                                        final String name =>
                                          context.words.libraryFinishedNextIn(
                                            name,
                                          ),
                                        _ =>
                                          context
                                              .words
                                              .libraryFinishedNextInTheSeries,
                                      },
                                    ),
                                    onTap: () => visit(
                                      ReaderLocation([
                                        'book',
                                        next.id,
                                      ], next.title),
                                    ),
                                  ),
                                ],
                                gap(18),
                                Wrap(
                                  alignment: WrapAlignment.center,
                                  spacing: 12,
                                  runSpacing: 10,
                                  children: [
                                    if (next == null)
                                      FinishedStep(
                                        context.words.libraryFinishedBackHome,
                                        null,
                                        () => visit(
                                          ReaderLocation.home,
                                          root: true,
                                        ),
                                        primary: true,
                                      )
                                    else
                                      FinishedStep(
                                        d.short
                                            ? context
                                                  .words
                                                  .libraryFinishedStartNext
                                            : context.words.libraryStartTitle(
                                                next.title,
                                              ),
                                        Icons.play_arrow,
                                        () => visit(
                                          ReaderLocation([
                                            'reader',
                                            next.id,
                                          ], next.title),
                                        ),
                                        primary: true,
                                      ),
                                    if (next == null || !d.mobile || d.short)
                                      FinishedStep(
                                        context.words.libraryFinishedYourNotes,
                                        Icons.edit_note,
                                        () => visit(
                                          const ReaderLocation(['notebook']),
                                          root: true,
                                        ),
                                      ),
                                  ],
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
                Positioned(
                  left: 14,
                  top: 6 + (d.mobile ? MediaQuery.paddingOf(context).top : 0),
                  child: SpokenTurn(
                    0,
                    child: circle(
                      context.words.commonClose,
                      Icons.close,
                      () => Navigator.maybePop(context),
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
      failure: later
          ? (_) => Notice(context.words.libraryFinishedLater, retry: again)
          : null,
      retry: again,
    ),
  );

  String summary(Details detail, ReadingPace pace) {
    final chapters = detail.chapters.length;
    final notes = math.max(
      detail.notes.length,
      detail.sections.fold<int>(0, (n, s) => n + ((s['notes'] as int?) ?? 0)),
    );
    final m = pace.minutes(detail.book.words, detail.book.minutes);
    return [
      if (m != null)
        context.words.libraryFinishedAbout(spelledTime(context.words, m)),
      if (chapters > 0) context.words.libraryChapterCount(chapters, chapters),
      if (notes > 0) context.words.libraryNoteCount(notes, notes),
    ].join(', ');
  }
}

class _Kept extends StatelessWidget {
  const _Kept(this.note);
  final Json note;
  @override
  Widget build(BuildContext context) {
    final body = notePiece((note['body'] as String?) ?? ''),
        quote = (note['quote'] as String?) ?? '';
    return Container(
      margin: const EdgeInsets.only(top: 18),
      width: double.infinity,
      padding: const EdgeInsets.all(18),
      decoration: BoxDecoration(
        color: Tones.of(context).control,
        borderRadius: BorderRadius.circular(
          onPhone(context, UiCorner.card, 16),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            body.isEmpty
                ? context.words.libraryFinishedLastPassage
                : context.words.libraryFinishedLastNote,
            14,
            color: muted,
            phone: PhoneText.second,
          ),
          gap(8),
          text(
            quote.isEmpty ? body : quote,
            19,
            book: true,
            lines: 5,
            height: 1.36,
            phone: PhoneText.body,
          ),
          if (quote.isNotEmpty && body.isNotEmpty) ...[
            gap(6),
            text(body, 15, lines: 3),
          ],
        ],
      ),
    );
  }
}
