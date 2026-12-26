import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'device_style.dart';
import 'display_options.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'reading_session.dart';

class PageHeading extends StatelessWidget {
  const PageHeading(
    this.session,
    this.book,
    this.r, {
    required this.quiet,
    this.about,
    this.slim = false,
    this.stacked = false,
    this.centered = false,
    this.foreground = Colors.white,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final bool quiet, slim, stacked, centered;
  final Color foreground;
  final VoidCallback? about;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), words = context.words;
    final art =
        StyleScope.of(
          context,
        )?.settings.chrome.enabled('playerArt', fallback: false) ??
        false;
    final chapter = chapterNumber(r);
    if (!quiet) {
      return Row(
        children: [
          if (art && d.w >= 356 && !d.short && !slim) ...[
            BookCover(session, book, d.mobile ? 34 : 45),
            gap(12),
          ],
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: centered
                  ? CrossAxisAlignment.center
                  : CrossAxisAlignment.start,
              children: [
                if (chapter != null)
                  text(
                    words.readerNumberedChapter(chapter),
                    d.mobile || slim || r.focus && d.w < 660 ? 13 : 16,
                    color: foreground.withValues(alpha: .74),
                    lines: 1,
                  ),
                text(
                  book.title,
                  d.short || slim
                      ? 18
                      : d.mobile || stacked
                      ? 24
                      : d.w < 1100
                      ? 25
                      : 30,
                  phone: d.short || slim ? PhoneText.body : PhoneText.heading,
                  bold: true,
                  color: foreground,
                  lines: d.short || slim || r.focus && !stacked ? 1 : 2,
                  height: r.focus ? 1.1 : 1.26,
                ),
              ],
            ),
          ),
        ],
      );
    }
    final label = _PageLabel(
      book.title,
      chapter == null ? null : words.readerNumberedChapter(chapter),
      pageInk(context, r),
      centered,
    );
    final target = about;
    return Align(
      alignment: centered ? Alignment.center : Alignment.centerLeft,
      child: target == null
          ? label
          : Press(
              [
                book.title,
                if (centered && chapter != null)
                  words.readerNumberedChapter(chapter),
                words.readerAboutBook,
              ].join(', '),
              target,
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Align(
                  widthFactor: 1,
                  alignment: centered ? Alignment.center : Alignment.centerLeft,
                  child: label,
                ),
              ),
              radius: 10,
            ),
    );
  }
}

double pageHeadingHeight(BuildContext context) {
  final d = displayOf(context);
  final minimum = d.mobile && !d.short && d.h >= 680
      ? 76.0
      : d.w < 660 && !d.narrow || d.h < 510
      ? 58.0
      : 88.0;
  return (MediaQuery.textScalerOf(context).scale(16) * 2.4 + 16).clamp(
    minimum,
    108.0,
  );
}

class _PageLabel extends StatelessWidget {
  const _PageLabel(this.title, this.detail, this.ink, this.centered);
  final String title;
  final String? detail;
  final Color ink;
  final bool centered;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: centered
        ? CrossAxisAlignment.center
        : CrossAxisAlignment.start,
    children: [
      if (centered && detail != null)
        SizedBox(height: MediaQuery.textScalerOf(context).scale(13) * 1.26),
      Flexible(
        child: text(
          title,
          16,
          bold: true,
          color: ink,
          lines: 1,
          phone: PhoneText.body,
        ),
      ),
      if (detail case final value?)
        Flexible(
          child: text(value, 13, color: ink.withValues(alpha: .73), lines: 1),
        ),
    ],
  );
}

bool centerPageHeading(BuildContext context) {
  final d = displayOf(context);
  return d.mobile &&
      d.w >= 360 &&
      MediaQuery.textScalerOf(context).scale(1) <= 1.25;
}

class TvPageHeading extends StatelessWidget {
  const TvPageHeading(
    this.title,
    this.detail,
    this.ink, {
    this.hint = false,
    super.key,
  });

  final String title, detail;
  final Color ink;
  final bool hint;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final side =
        MediaQuery.sizeOf(context).width < 1250 ||
            MediaQuery.textScalerOf(context).scale(23) > 30
        ? 28
        : 20;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 92, vertical: 36),
      child: Row(
        children: [
          Spacer(flex: side),
          Expanded(
            flex: 100 - 2 * side,
            child: text(
              words.tvReaderTitleChapter(title, detail),
              26,
              align: TextAlign.center,
              color: ink.withValues(alpha: .94),
              lines: 1,
              phone: PhoneText.heading,
            ),
          ),
          Expanded(
            flex: side,
            child: Visibility.maintain(
              visible: hint,
              child: text(
                words.tvReaderSelectForControls,
                23,
                align: TextAlign.end,
                color: ink.withValues(alpha: .72),
                lines: 2,
                phone: PhoneText.heading,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class OpeningPage extends StatelessWidget {
  const OpeningPage(
    this.title, {
    this.resuming = false,
    this.chapter,
    super.key,
  });
  final bool resuming;
  final int? chapter;
  final String title;

  @override
  Widget build(BuildContext context) {
    final settings = StyleScope.of(context)?.settings;
    final tone = settings == null
        ? PageTone.night
        : PageTone.from(context, settings);
    final palette = tone.palette(context);
    if (displayOf(context).couch) {
      return ColoredBox(
        color: palette.background,
        child: SafeArea(
          child: Align(
            alignment: Alignment.topCenter,
            child: TvPageHeading(
              title,
              context.words.commonLoading,
              palette.ink,
            ),
          ),
        ),
      );
    }
    final centered = centerPageHeading(context);
    return ColoredBox(
      color: palette.background,
      child: SafeArea(
        child: Align(
          alignment: Alignment.topCenter,
          child: Container(
            alignment: centered
                ? Alignment.center
                : AlignmentDirectional.centerStart,
            padding: EdgeInsets.symmetric(horizontal: centered ? 118 : 64),
            height: pageHeadingHeight(context),
            child: _PageLabel(
              title,
              resuming
                  ? (chapter == null
                        ? null
                        : context.words.readerNumberedChapter(chapter!))
                  : context.words.commonLoading,
              palette.ink,
              centered,
            ),
          ),
        ),
      ),
    );
  }
}
