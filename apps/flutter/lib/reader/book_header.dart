import 'package:flutter/material.dart';

import '../data/discovery.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/cover_layout.dart';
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
    required this.writer,
    this.series,
    required this.tab,
    super.key,
  });
  final LibrarySession session;
  final Details detail;
  final VoidCallback read, listen, more, showChapters;
  final int tab;
  final ValueChanged<String>? writer;
  final VoidCallback? series;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final book = detail.book;
    final w = context.words;
    final actions = _BookControls(session, detail, read, listen, more);
    final centered = !d.wide && !d.short;
    final tv = d.couch;
    final author = book.author ?? detail.writers.firstOrNull;
    final facts = detail.facts(context);
    Widget cover(double h) => Hero(
      tag: ('featured', book.id),
      child: BookCover(session, book, h, lifted: true),
    );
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
    final size = tv
        ? 89.0
        : d.short
        ? 33.0
        : d.wide
        ? d.w * .046
        : d.split
        ? 61.0
        : 40.0;
    final seriesLine = detail.seriesLine(w, short: true);
    final width = d.wide || d.short ? d.w * .47 : d.w - 40;
    final height = d.detailHeight.clamp(128.0, 480.0);
    final titleWidth = centered
        ? width
        : (d.w - height * .704) / 2 - d.inset - 16;
    Widget link(String label, Widget content, VoidCallback? open) =>
        open == null
        ? content
        : Press(
            label,
            open,
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44),
              child: Align(
                alignment: centered ? Alignment.center : Alignment.centerLeft,
                widthFactor: 1,
                child: content,
              ),
            ),
            radius: 8,
          );
    final title = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        if (seriesLine != null)
          link(
            seriesLine,
            text(
              seriesLine.toUpperCase(),
              tv
                  ? 23
                  : d.split
                  ? 15
                  : 12,
              tracking: 1.5,
              bold: true,
              lines: 1,
            ),
            series,
          ),
        Semantics(
          header: true,
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: text(
              book.title,
              size,
              book: true,
              tracking: -size * .025,
              height: 1.07,
              weight: FontWeight.w500,
            ),
          ),
        ),
        if (facts.isNotEmpty) ...[
          gap(tv ? 11 : 6),
          text(
            facts,
            tv
                ? 27
                : d.mobile
                ? 14
                : 16,
            color: muted,
            lines: 2,
            align: centered ? TextAlign.center : TextAlign.start,
          ),
        ],
      ],
    );
    final by = Column(
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.end,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (author != null)
          link(
            w.libraryBookBy(author),
            text(
              [w.libraryBookBy(author), if (writer != null) '›'].join('  '),
              tv
                  ? 29
                  : d.mobile
                  ? 15
                  : 18,
              lines: 2,
              color: muted,
              align: centered ? TextAlign.center : TextAlign.end,
            ),
            writer == null ? null : () => writer!(author),
          ),
        if (book.percent > 0) BookProgress(detail),
        if (book.loan case final loan?) LoanLine(loan),
      ],
    );
    final summary = (tv || tab != 2) && detail.about['summary'] is String
        ? Padding(
            padding: EdgeInsets.only(
              top: d.short ? 10 : 17,
              bottom: d.short ? 10 : 18,
            ),
            child: text(
              detail.about['summary'] as String,
              tv
                  ? 28
                  : d.split
                  ? 19
                  : 17,
              height: 1.38,
              lines: centered ? 4 : 3,
            ),
          )
        : gap(14);
    final edge = d.mobile ? 20.0 : d.inset;
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: edge),
      child: Column(
        children: [
          if (centered) ...[
            gap(d.mobile ? 36 : d.detailTop),
            cover(height),
            gap(20),
            title,
            by,
            gap(18),
            actions,
            summary,
          ] else
            Stack(
              alignment: Alignment.topCenter,
              children: [
                Padding(
                  padding: EdgeInsets.only(top: d.detailTop),
                  child: cover(height),
                ),
                Padding(
                  padding: EdgeInsets.only(
                    top:
                        d.h *
                        (tv
                            ? .415
                            : d.short
                            ? .33
                            : d.h <= 650
                            ? .32
                            : .41),
                  ),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.end,
                    children: [
                      SizedBox(
                        width: width,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            SizedBox(
                              width: titleWidth.clamp(96.0, width),
                              child: title,
                            ),
                            ConstrainedBox(
                              constraints: BoxConstraints(
                                maxWidth: d.short || d.h < 700
                                    ? titleWidth.clamp(96.0, width)
                                    : width,
                              ),
                              child: summary,
                            ),
                            actions,
                          ],
                        ),
                      ),
                      gap(16),
                      Expanded(
                        child: Padding(
                          padding: EdgeInsets.only(top: height * .2),
                          child: by,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          if (detail.starting) ...[gap(16), BeforeReading(detail)],
        ],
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
          alignment: d.wide ? WrapAlignment.start : WrapAlignment.center,
          spacing: tv ? 20 : 10,
          runSpacing: 10,
          children: [start, ...other],
        );
      },
    );
  }
}
