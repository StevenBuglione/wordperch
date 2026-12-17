import 'page_icons.dart';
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
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final bool quiet, slim, stacked;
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
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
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
      alignment: Alignment.centerLeft,
      child: target == null
          ? label
          : Press(
              '${book.title}, ${words.readerAboutBook}',
              target,
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Align(
                  widthFactor: 1,
                  alignment: Alignment.centerLeft,
                  child: label,
                ),
              ),
              radius: 10,
            ),
    );
  }
}

class PageActions extends StatelessWidget {
  const PageActions({
    required this.ask,
    required this.account,
    required this.hide,
    required this.contents,
    required this.talk,
    required this.below,
    required this.slim,
    super.key,
  });
  final VoidCallback? ask;
  final Future<String?> account;
  final VoidCallback contents, hide;
  final ValueChanged<String> talk;
  final bool below, slim;
  void open(VoidCallback run) {
    hide();
    run();
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return FutureBuilder<String?>(
      future: ask == null ? null : account,
      builder: (context, data) {
        final id = data.data;
        final options = <(String, PageIcon, VoidCallback)>[
          (words.readerContents, PageIcon.list, () => open(contents)),
          if (ask != null) (words.readerAsk, PageIcon.mic, () => open(ask!)),
          if (id != null && ask != null)
            (words.readerTalk, PageIcon.audioLines, () => open(() => talk(id))),
        ];
        Widget button((String, PageIcon, VoidCallback) option) => Press(
          option.$1,
          option.$3,
          Container(
            height: slim ? 44 : 48,
            alignment: below ? Alignment.center : null,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(30),
              color: Colors.white.withValues(alpha: .06),
            ),
            padding: EdgeInsets.symmetric(horizontal: below ? 8 : 16),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                option.$2.glyph(Colors.white, size: 18),
                gap(8),
                Flexible(
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(option.$1, 14, bold: true),
                  ),
                ),
              ],
            ),
          ),
        );
        if (!below) {
          return Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final (i, v) in options.indexed) ...[
                if (i > 0) gap(10),
                button(v),
              ],
            ],
          );
        }
        return LayoutBuilder(
          builder: (context, box) {
            final width =
                (box.maxWidth - (options.length - 1) * 10) / options.length;
            return Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                for (final v in options)
                  SizedBox(
                    width: width < 106 ? box.maxWidth : width,
                    child: button(v),
                  ),
              ],
            );
          },
        );
      },
    );
  }
}
