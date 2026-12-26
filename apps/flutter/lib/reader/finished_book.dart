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
import 'artwork.dart';
import 'components.dart';
import 'device_style.dart';
import 'finished_parts.dart';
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
  bool busy = true;
  String? message;
  @override
  void initState() {
    super.initState();
    unawaited(marks(finish: widget.mark));
  }

  Future<void> marks({bool finish = false, String? choice}) async {
    final remote = widget.session.browse;
    message = null;
    try {
      final values = finish
          ? await remote.change(widget.id, 'finished', true)
          : choice != null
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
      final words = context.words;
      message = finish
          ? words.libraryFinishedMarkFailed(humanError(e))
          : choice != null
          ? words.libraryFinishedRatingFailed(humanError(e))
          : humanError(e);
    } finally {
      if (mounted) setState(() => busy = false);
    }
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
        final d = displayOf(context), tv = d.couch;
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
        final bodySize = tv ? 26.0 : onPhone(context, 17, 16);
        return BookLight(
          widget.session,
          book,
          SafeArea(
            top: !d.mobile,
            bottom: !d.mobile,
            child: Stack(
              children: [
                Positioned.fill(
                  child: ClearTop(
                    enabled: d.mobile,
                    clock: MediaQuery.paddingOf(context).top,
                    child: SingleChildScrollView(
                      padding:
                          EdgeInsets.symmetric(
                            horizontal: d.mobile ? 20 : 40,
                            vertical: tv ? 64 : 52,
                          ) +
                          (d.mobile
                              ? MediaQuery.paddingOf(
                                  context,
                                ).copyWith(left: 0, right: 0)
                              : EdgeInsets.zero),
                      child: Center(
                        child: ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: tv ? 1040 : 700,
                          ),
                          child: Column(
                            children: [
                              if (!d.short) ...[
                                BookCover(
                                  widget.session,
                                  book,
                                  tv
                                      ? 180
                                      : d.mobile
                                      ? 115
                                      : 146,
                                  cut: CoverCut.whole,
                                ),
                                gap(20),
                              ],
                              Semantics(
                                header: true,
                                child: text(
                                  context.words.settingsFinished,
                                  tv ? 34 : 20,
                                  bold: true,
                                ),
                              ),
                              gap(8),
                              text(
                                book.title,
                                tv
                                    ? 46
                                    : d.mobile
                                    ? 28
                                    : 38,
                                book: !d.mobile && !tv,
                                weight: d.mobile || tv ? FontWeight.w700 : null,
                                tracking: d.mobile ? -.85 : 0,
                                lines: 3,
                                align: TextAlign.center,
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
                                  lines: 3,
                                  align: TextAlign.center,
                                  color: muted,
                                ),
                              ],
                              if (kept.isNotEmpty && !d.short && !tv)
                                _Kept(kept.first),
                              gap(22),
                              text(
                                tv
                                    ? context.words.couchHowWasIt
                                    : context.words.libraryFinishedHowWasIt,
                                bodySize,
                                lines: 2,
                                align: TextAlign.center,
                              ),
                              gap(tv ? 24 : 8),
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
                                    style: tv
                                        ? TextStyle(fontSize: bodySize)
                                        : null,
                                  ),
                                ),
                              if (next != null) ...[
                                gap(18),
                                ListTile(
                                  leading: BookCover(widget.session, next, 54),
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
                                    style: tv
                                        ? const TextStyle(fontSize: 24)
                                        : null,
                                  ),
                                  onTap: tv
                                      ? null
                                      : () => visit(
                                          ReaderLocation([
                                            'book',
                                            next.id,
                                          ], next.title),
                                        ),
                                ),
                              ],
                              gap(tv ? 40 : 18),
                              Wrap(
                                alignment: WrapAlignment.center,
                                spacing: tv ? 24 : 12,
                                runSpacing: tv ? 24 : 10,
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
                                        const ReaderLocation([
                                          'notebook',
                                        ], 'Notebook'),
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
                if (!tv)
                  Positioned(
                    left: 14,
                    top: 6 + (d.mobile ? MediaQuery.paddingOf(context).top : 0),
                    child: circle(
                      context.words.commonClose,
                      Icons.close,
                      () => Navigator.maybePop(context),
                    ),
                  ),
              ],
            ),
          ),
        );
      },
      retry: () =>
          setState(() => result = widget.session.catalog.details(widget.id)),
    ),
  );

  String summary(Details detail, ReadingPace pace) {
    final chapters = detail.sections.where((s) => s['chapter'] != null).length;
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
    final tv = displayOf(context).couch;
    return Container(
      margin: const EdgeInsets.only(top: 18),
      width: double.infinity,
      padding: EdgeInsets.all(tv ? 26 : 18),
      decoration: BoxDecoration(
        color: Tones.of(context).control,
        borderRadius: BorderRadius.circular(
          tv ? 22 : onPhone(context, UiCorner.card, 16),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            body.isEmpty
                ? context.words.libraryFinishedLastPassage
                : context.words.libraryFinishedLastNote,
            tv ? 21 : 14,
            color: muted,
            phone: PhoneText.second,
          ),
          gap(8),
          text(
            quote.isEmpty ? body : quote,
            tv ? 28 : 19,
            book: true,
            lines: 5,
            height: 1.36,
            phone: PhoneText.body,
          ),
          if (quote.isNotEmpty && body.isNotEmpty) ...[
            gap(6),
            text(body, tv ? 21 : 15, lines: 3),
          ],
        ],
      ),
    );
  }
}
