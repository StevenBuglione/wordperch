import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/discovery.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'book_overview.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'loan_actions.dart';

class BookHeading extends StatelessWidget {
  const BookHeading(
    this.session,
    this.detail, {
    required this.read,
    required this.listen,
    required this.more,
    required this.showChapters,
    required this.tab,
    super.key,
  });
  final LibrarySession session;
  final Details detail;
  final VoidCallback read, listen, more, showChapters;
  final int tab;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final book = detail.book;
    final w = context.words;
    final actions = _BookControls(session, detail, read, listen, more);
    final centered = d.mobile && !d.short;
    final narrow = d.w < 900;
    final tv = d.couch;
    final author = book.author ?? detail.writers.firstOrNull;
    final facts = detail.facts(context);
    Widget cover(double h) => BookCover(session, book, h, lifted: true);
    if (d.mobile && tab != 0) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(76, 10, 18, 0),
        child: Row(
          spacing: 12,
          children: [
            Press(w.libraryBookChapters, showChapters, cover(54), radius: 4),
            Expanded(
              child: Semantics(
                header: true,
                child: text(book.title, 20, book: true, lines: 2),
              ),
            ),
            circle(w.clientBookActions, Icons.more_horiz, more),
          ],
        ),
      );
    }
    final double size = tv
        ? (book.title.length > 20 ? 86 : 112)
        : d.short
        ? 34
        : centered
        ? 40
        : narrow
        ? 43
        : 66;
    final series = detail.seriesLine(w);
    final meta = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      spacing: tv
          ? 22
          : d.mobile
          ? 8
          : 12,
      children: [
        if (!tv && detail.starting)
          text(
            w.libraryBookBeforeYouBegin,
            d.mobile ? 13 : 14,
            color: muted,
            bold: true,
          ),
        Semantics(
          header: true,
          child: text(
            book.title,
            size,
            bold: tv,
            book: true,
            lines: 2,
            align: centered ? TextAlign.center : TextAlign.start,
            height: 1,
          ),
        ),
        if (author != null)
          text(
            d.mobile ? author : [w.libraryBookBy(author), ?series].join(' · '),
            tv
                ? 30
                : d.mobile
                ? 15
                : 19,
            lines: 1,
          ),
        if (!d.mobile) ...[
          if (facts.isNotEmpty)
            text(facts, tv ? 24 : 15, lines: 1, color: muted),
          if ((tv || tab != 2) && detail.about['summary'] is String)
            ConstrainedBox(
              constraints: BoxConstraints(maxWidth: tv ? 760 : 520),
              child: text(
                detail.about['summary'] as String,
                tv ? 26 : 16,
                height: 1.38,
                lines: detail.starting ? 3 : 4,
              ),
            ),
          if (detail.starting)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: BeforeReading(detail),
            ),
          Padding(
            padding: EdgeInsets.only(top: tv ? 8 : 10),
            child: actions,
          ),
        ],
        if (book.percent > 0) BookProgress(detail),
        if (book.loan case final loan?) LoanLine(loan),
        if (d.short)
          Padding(padding: const EdgeInsets.only(top: 8), child: actions),
      ],
    );
    if (d.mobile) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (centered) ...[
              gap(22),
              Center(child: cover(210)),
              gap(18),
              meta,
            ] else
              Padding(
                padding: const EdgeInsets.fromLTRB(58, 16, 8, 0),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 24,
                  children: [
                    cover(194),
                    Flexible(
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 380),
                        child: Padding(
                          padding: const EdgeInsets.only(top: 12),
                          child: meta,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            if (detail.starting) ...[gap(24), BeforeReading(detail)],
            if (centered) ...[gap(detail.starting ? 16 : 24), actions],
          ],
        ),
      );
    }
    final double height = tv
        ? math.min(512, d.w * .29)
        : narrow
        ? 256
        : 375;
    return ConstrainedBox(
      constraints: BoxConstraints(
        minHeight: tv ? math.min(690, d.h * .68) : 432,
      ),
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          tv ? 90 : 40,
          tv ? 96 : 48,
          tv ? math.min(210, d.w * .11) : 40,
          0,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Align(
                alignment: Alignment.topLeft,
                child: ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: tv ? 1100 : 670),
                  child: Padding(
                    padding: EdgeInsets.only(top: tv ? 0 : 38),
                    child: meta,
                  ),
                ),
              ),
            ),
            gap(34),
            cover(height),
          ],
        ),
      ),
    );
  }
}

class _BookControls extends StatelessWidget {
  const _BookControls(
    this.session,
    this.detail,
    this.read,
    this.listen,
    this.more,
  );
  final LibrarySession session;
  final Details detail;
  final VoidCallback read, listen, more;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final book = detail.book;
    final tv = d.couch;
    if (tv && !detail.canRead) {
      return text(w.libraryBookCantRead, 24, color: muted);
    }
    return FutureBuilder<ReadingWay>(
      future: session.openingWay(book.id),
      builder: (context, s) {
        final mode = s.data ?? ReadingWay.page;
        final (name, icon) = readingAction(w, mode, book.percent > 0);
        final label = !detail.canRead
            ? w.libraryBookCantOpen
            : d.mobile || d.w < 900
            ? (book.percent > 0 ? w.libraryBookResume : w.libraryStart)
            : name;
        final double size = tv
            ? 76
            : d.mobile
            ? 50
            : 44;
        final start = detail.canRead
            ? action(
                label,
                icon,
                read,
                primary: true,
                size: size,
                tv: tv,
                first: tv,
              )
            : Semantics(
                enabled: false,
                button: true,
                child: Container(
                  alignment: Alignment.center,
                  height: size,
                  decoration: pane(),
                  child: text(label, 16, color: muted),
                ),
              );
        final other = [
          if (detail.canRead && mode != ReadingWay.listen)
            action(
              w.libraryListen,
              Icons.headphones_outlined,
              listen,
              only: !tv,
              tv: tv,
              size: size,
            ),
          action(
            w.clientBookActions,
            Icons.more_horiz,
            more,
            only: !tv,
            tv: tv,
            size: size,
          ),
        ];
        if (d.mobile) {
          return Row(
            spacing: 10,
            children: [
              Expanded(child: start),
              ...other,
            ],
          );
        }
        return Wrap(
          spacing: tv ? 20 : 10,
          runSpacing: 10,
          children: [start, ...other],
        );
      },
    );
  }
}
