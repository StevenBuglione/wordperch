import 'package:flutter/material.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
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
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final bool quiet, slim, stacked, centered;
  final VoidCallback? about;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), words = context.words;
    final art =
        StyleScope.of(
          context,
        )?.settings.chrome.enabled('playerArt', fallback: false) ??
        false;
    final chapter = r.chapter(r.href);
    final ink = pageInk(r);
    final color = quiet ? ink : Colors.white;
    final label = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        if (quiet && centered && chapter != null)
          SizedBox(height: MediaQuery.textScalerOf(context).scale(13) * 1.26),
        if (!quiet && chapter != null)
          text(
            words.readerNumberedChapter(chapter),
            d.mobile || slim || r.focus && d.w < 660 ? 13 : 16,
            color: color.withValues(alpha: .74),
            lines: 1,
          ),
        text(
          book.title,
          quiet
              ? 16
              : d.short || slim
              ? 18
              : d.mobile || stacked
              ? 24
              : d.w < 1100
              ? 25
              : 30,
          bold: true,
          color: color,
          lines: quiet || d.short || slim || r.focus && !stacked ? 1 : 2,
          height: r.focus ? 1.1 : 1.26,
        ),
        if (quiet && chapter != null)
          text(
            words.readerNumberedChapter(chapter),
            13,
            color: color.withValues(alpha: .73),
            lines: 1,
          ),
      ],
    );
    if (!quiet) {
      return Row(
        children: [
          if (art && d.w >= 356 && !d.short && !slim) ...[
            BookCover(session, book, d.mobile ? 34 : 45),
            gap(12),
          ],
          Expanded(child: label),
        ],
      );
    }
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
