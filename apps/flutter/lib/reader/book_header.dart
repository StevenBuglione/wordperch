import 'package:material_ui/material_ui.dart';

import '../data/discovery.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/named_line.dart';
import '../ui/riding_title.dart';
import '../ui/wp_glyph.dart';
import 'again.dart';
import 'artwork.dart';
import 'book_labels.dart';
import 'book_overview.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'cover_stage.dart';
import 'front/reading_length.dart';
import 'front/series_order.dart';
import 'gone_book.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listening/recorded_line.dart';
import 'loan_actions.dart';
import 'phone_book_actions.dart';

class BookHeading extends StatelessWidget {
  const BookHeading(
    this.session,
    this.detail, {
    required this.read,
    required this.listen,
    required this.more,
    required this.showChapters,
    required this.notes,
    required this.writer,
    this.series,
    required this.tab,
    this.jacketKey,
    this.docked = false,
    super.key,
  });
  final LibrarySession session;
  final Details detail;
  final VoidCallback read, listen, more, showChapters, notes;
  final int tab;
  final Key? jacketKey;
  final bool docked;
  final ValueChanged<String>? writer;
  final VoidCallback? series;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final book = detail.book;
    final w = context.words;
    final actions = detail.unavailable
        ? GoneBook(detail, notes, centred: !d.sideTitle)
        : _BookControls(session, detail, read, listen, more);
    final centered = !d.sideTitle;
    final tv = d.couch;
    final phone = d.mobile && !d.short;
    final author = book.author ?? detail.writers.firstOrNull;

    Widget cover(double h) => linkedJacket(
      context,
      BookCover(
        session,
        book,
        h,
        lifted: true,
        marked: false,
        cut: CoverCut.whole,
      ),
      key: jacketKey,
    );
    if (d.mobile && tab != 0) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(76, 10, 76, 0),
        child: Row(
          spacing: 12,
          children: [
            Press(w.libraryBookChapters, showChapters, cover(54), radius: 4),
            Expanded(
              child: Semantics(
                header: true,
                child: text(
                  book.title,
                  20,
                  bold: true,
                  tracking: -.4,
                  lines: 2,
                ),
              ),
            ),
          ],
        ),
      );
    }
    final seriesLine = detail.seriesLine(w, short: true);
    final height = d.coverHeight(context, detail: true);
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
    final seriesLink =
        !phone && seriesLine != null && series != null && tab == 0
        ? link(
            seriesLine,
            text(
              '$seriesLine  ›',
              tv ? 24 : 16,
              lines: 1,
              color: muted,
              phone: PhoneText.second,
            ),
            series,
          )
        : null;
    final title = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        if (d.sidePanels) ?seriesLink,
        Semantics(
          header: true,
          child: d.readerChrome
              ? LargeTitle(PhoneCoverTitle(book.title))
              : text(
                  book.title,
                  d.displayTitle,
                  tracking: -.85,
                  lines: 2,
                  weight: FontWeight.w700,
                  height: 1.08,
                  align: centered ? TextAlign.center : TextAlign.start,
                ),
        ),
        if (author != null)
          link(
            w.libraryBookBy(author),
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(
                  child: text(
                    author,
                    tv
                        ? 29
                        : d.short
                        ? 17
                        : 20,
                    lines: phone ? 2 : 1,
                    align: centered ? TextAlign.center : TextAlign.start,
                    tracking: -.4,
                  ),
                ),
                if ((phone || d.sidePanels) && writer != null) ...[
                  gap(4),
                  WpGlyph(
                    Icons.chevron_right,
                    size: 17,
                    color: Tones.of(context).coverCaption,
                  ),
                ],
              ],
            ),
            writer == null ? null : () => writer!(author),
          ),
      ],
    );
    return Column(
      children: [
        CoverStage(
          detail: true,
          art: cover(height),
          introduction: title,
          progress: Column(
            crossAxisAlignment: centered
                ? CrossAxisAlignment.center
                : CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              if (book.over)
                FinishedLine(book, centred: centered)
              else if (d.mobile && book.percent > 0)
                NamedLine(
                  shortChapter(w, book.chapterSaid, book.chapterTitle) ?? '',
                  line: (chapter) => d.progressCaption(context, [
                    if (chapter.isNotEmpty) chapter,
                    soFar(context, book),
                  ]),
                  16,
                  color: Tones.of(context).coverCaption,
                  align: centered ? TextAlign.center : TextAlign.start,
                  phone: PhoneText.body,
                )
              else if (book.percent > 0)
                BookProgress(detail)
              else if (detail.facts(context).isNotEmpty)
                text(
                  detail.facts(context),
                  tv ? 25 : 15,
                  lines: 2,
                  color: muted,
                  align: centered ? TextAlign.center : TextAlign.start,
                ),
              if (book.recording case final copy?)
                RecordedLine(book, copy, details: detail.recording),
              if (book.loan case final loan?) LoanLine(loan),
            ],
          ),
          actions: docked && detail.opens ? null : actions,
          aside: d.short && d.sideTitle && seriesLink != null
              ? Align(
                  alignment: AlignmentDirectional.bottomEnd,
                  heightFactor: 1,
                  child: seriesLink,
                )
              : tv &&
                    detail.about['summary'] is String &&
                    SeriesOrder.before(detail) == null
              ? text(
                  detail.about['summary'] as String,
                  26,
                  height: 1.36,
                  lines: 5,
                  color: muted,
                  phone: PhoneText.heading,
                )
              : null,
        ),
        if (seriesLink != null && !d.sidePanels && !(d.short && d.sideTitle))
          Padding(
            padding: EdgeInsets.symmetric(horizontal: d.discoveryEdge),
            child: Align(
              alignment: d.mobile && !d.short
                  ? Alignment.center
                  : AlignmentDirectional.centerStart,
              child: seriesLink,
            ),
          ),
        if (!phone && detail.starting) ...[gap(16), BeforeReading(detail)],
      ],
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
    if (d.readerChrome && detail.opens || book.heard != null && !tv) {
      return PhoneBookActions(session, book, read: read, listen: listen);
    }
    if (tv && !detail.canRead) {
      return text(
        w.libraryBookCantRead,
        24,
        color: muted,
        phone: PhoneText.heading,
      );
    }
    return FutureBuilder<ReadingWay>(
      future: session.openingWay(book.id),
      builder: (context, s) {
        final mode = s.data ?? ReadingWay.page;
        final (name, icon) = readingAction(w, mode, book.percent > 0);
        final again = book.over && detail.canRead ? session.readAgain : null;
        final label = !detail.canRead
            ? w.libraryBookCantOpen
            : again != null
            ? mode == ReadingWay.listen
                  ? w.libraryListenAgain
                  : w.libraryReadAgain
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
                again == null ? read : () => again(book, way: mode),
                primary: true,
                prominent: d.mobile && !d.short,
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
                  child: text(label, 16, color: muted, phone: PhoneText.second),
                ),
              );
        final other = [
          if (detail.canRead && mode != ReadingWay.listen)
            action(
              again == null ? w.libraryListen : w.libraryListenAgain,
              Icons.headphones_outlined,
              again == null
                  ? listen
                  : () => again(book, way: ReadingWay.listen),
              only: true,
              tv: tv,
              size: size,
            ),
          if (tv)
            action(
              w.clientBookActions,
              Icons.more_horiz,
              more,
              only: true,
              tv: tv,
              size: size,
            ),
        ];
        if (d.mobile && !d.short) {
          return Wrap(
            alignment: WrapAlignment.center,
            runSpacing: 10,
            spacing: 10,
            children: [start, ...other],
          );
        }
        return Wrap(
          alignment: d.sideTitle ? WrapAlignment.start : WrapAlignment.center,
          spacing: tv ? 20 : 10,
          runSpacing: 10,
          children: [start, ...other],
        );
      },
    );
  }
}
