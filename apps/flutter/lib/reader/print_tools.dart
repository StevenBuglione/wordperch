import 'package:material_ui/material_ui.dart';

import '../data/bookmarks.dart';
import '../data/catalog.dart';
import '../domain/print_layout.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

Future<Bookmark?> printBookmarks(
  BuildContext context,
  PrintLayout layout,
  List<Bookmark> bookmarks,
) {
  final items =
      bookmarks.where((b) => layout.pageOf(b.href, b.offset) >= 0).toList()
        ..sort(
          (a, b) => layout
              .pageOf(a.href, a.offset)
              .compareTo(layout.pageOf(b.href, b.offset)),
        );
  return showPanel<Bookmark>(
    context,
    Builder(
      builder: (c) => Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    context.words.readerBookmarks,
                    21,
                    bold: true,
                    phone: PhoneText.lead,
                  ),
                ),
              ),
              if (displayOf(c).mobile)
                circle(
                  c.words.commonClose,
                  Icons.close_rounded,
                  () => Navigator.pop(c),
                ),
            ],
          ),
          gap(12),
          if (items.isEmpty)
            text(context.words.clientNoBookmarksYet, 17, color: muted),
          for (final item in items)
            ListTile(
              leading: const WpGlyph(Icons.bookmark),
              title: Text(
                context.words.readerOriginalPage(
                  layout.pageOf(item.href, item.offset) + 1,
                ),
              ),
              subtitle:
                  item.excerpt ==
                      'Page ${layout.pageOf(item.href, item.offset) + 1}'
                  ? null
                  : Text(
                      item.excerpt,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
              onTap: () => Navigator.pop(c, item),
            ),
        ],
      ),
    ),
  );
}

Future<void> comicDisplay(BuildContext context, ReadingSession r, bool wide) {
  final layout = r.print!;
  final mobile = displayOf(context).mobile, facing = displayOf(context).roomy;
  final options = ListenableBuilder(
    listenable: r,
    builder: (c, _) {
      final rtl = r.look.rightToLeft(layout.rtl);
      final mode = r.look.comicLayout(wide);
      Widget option(String label, bool chosen, VoidCallback apply) => mobile
          ? Semantics(
              checked: chosen,
              child: Press(
                label,
                apply,
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 10,
                  ),
                  constraints: const BoxConstraints(minHeight: 48),
                  child: Row(
                    spacing: 10,
                    children: [
                      SizedBox.square(
                        dimension: 20,
                        child: chosen
                            ? const WpGlyph(Icons.check, size: 19)
                            : null,
                      ),
                      Expanded(child: text(label, 17)),
                    ],
                  ),
                ),
                radius: 16,
              ),
            )
          : ListTile(
              title: Text(label),
              selected: chosen,
              trailing: chosen ? const WpGlyph(Icons.check) : null,
              onTap: apply,
            );
      final series = layout.series?.trim();
      Widget heading(String name) => mobile
          ? Padding(
              padding: const EdgeInsets.fromLTRB(12, 8, 12, 4),
              child: text(
                name,
                14,
                weight: FontWeight.w600,
                color: muted,
                phone: PhoneText.second,
              ),
            )
          : text(name, 20, bold: true);
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          heading(context.words.readerComicDirection),
          option(
            context.words.readerComicLtr,
            !rtl,
            () => r.appearance((s) => s.setDirection(false)),
          ),
          option(
            context.words.readerComicRtl,
            rtl,
            () => r.appearance((s) => s.setDirection(true)),
          ),
          if (mobile)
            const Divider(height: 12, indent: 10, endIndent: 10)
          else
            gap(18),
          heading(context.words.clientPageLayout),
          option(
            context.words.readerComicSingle,
            mode == 'single' || !facing && mode == 'two',
            () => r.appearance((s) => s.setComicLayout('single')),
          ),
          if (facing)
            option(
              context.words.readerComicTwo,
              mode == 'two',
              () => r.appearance((s) => s.setComicLayout('two')),
            ),
          option(
            context.words.readerScroll,
            mode == 'scroll',
            () => r.appearance((s) => s.setComicLayout('scroll')),
          ),
          Padding(
            padding: EdgeInsets.fromLTRB(
              mobile ? 12 : 0,
              10,
              mobile ? 12 : 0,
              8,
            ),
            child: text(
              series == null || series.isEmpty
                  ? context.words.readerComicSavedBook
                  : context.words.readerComicSaved(series),
              15,
              color: muted,
            ),
          ),
        ],
      );
    },
  );
  if (mobile) {
    return showGlassPopover<void>(
      context,
      dismiss: context.words.commonClose,
      origin: AlignmentDirectional.topEnd,
      width: 292,
      builder: (_) => options,
    );
  }
  return showPanel<void>(context, options);
}

class IssueEnd extends StatefulWidget {
  const IssueEnd(this.reader, this.book, this.close, {super.key});
  final ReadingSession reader;
  final CatalogBook book;
  final Future<void> Function({CatalogBook? next}) close;
  @override
  State<IssueEnd> createState() => _IssueEnd();
}

class _IssueEnd extends State<IssueEnd> {
  late final next = widget.reader.images.next(widget.book.id);
  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            text(
              context.words.readerComicEnd,
              16,
              color: muted,
              phone: PhoneText.second,
            ),
            gap(8),
            text(
              widget.book.title,
              26,
              bold: true,
              align: TextAlign.center,
              phone: PhoneText.heading,
            ),
            gap(24),
            FutureBuilder(
              future: next,
              builder: (c, s) {
                if (s.connectionState != ConnectionState.done) {
                  return const CircularProgressIndicator();
                }
                final book = s.data?.book;
                if (s.hasError) {
                  return text(humanError(s.error!), 16, phone: PhoneText.body);
                }
                if (book == null) {
                  return text(
                    context.words.clientThisIsTheLastIssueInYour,
                    16,
                    color: muted,
                    phone: PhoneText.second,
                  );
                }
                return Column(
                  children: [
                    text(
                      context.words.readerComicNextIssue,
                      16,
                      color: muted,
                      phone: PhoneText.second,
                    ),
                    gap(8),
                    text(
                      book.title,
                      22,
                      align: TextAlign.center,
                      phone: PhoneText.lead,
                    ),
                    if (s.data!.skipped.isNotEmpty)
                      text(
                        context.words.readerMissingIssues(
                          s.data!.skipped.join(', '),
                        ),
                        16,
                        color: muted,
                        phone: PhoneText.second,
                      ),
                    gap(16),
                    action(
                      context.words.clientReadNext,
                      Icons.arrow_forward,
                      () => widget.close(next: book),
                      primary: true,
                    ),
                  ],
                );
              },
            ),
            gap(16),
            action(context.words.commonClose, Icons.close, widget.close),
          ],
        ),
      ),
    ),
  );
}
