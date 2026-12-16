import 'package:flutter/material.dart';
import '../data/bookmarks.dart';
import '../data/catalog.dart';
import '../domain/print_layout.dart';
import '../kit.dart';
import 'components.dart';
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
          text('Bookmarks', 23, bold: true),
          gap(12),
          if (items.isEmpty) text('No bookmarks yet.', 17, color: muted),
          for (final item in items)
            ListTile(
              leading: const Icon(Icons.bookmark),
              title: Text('Page ${layout.pageOf(item.href, item.offset) + 1}'),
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
  final mobile = displayOf(context).mobile;
  return showPanel<void>(
    context,
    ListenableBuilder(
      listenable: r,
      builder: (c, _) {
        final rtl = r.look.rightToLeft(layout.rtl);
        final mode = r.look.comicLayout(wide);
        Widget option(String label, bool chosen, VoidCallback apply) =>
            ListTile(
              title: Text(label),
              selected: chosen,
              trailing: chosen ? const Icon(Icons.check) : null,
              onTap: apply,
            );
        final series = layout.series?.trim();
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text('Reading direction', 20, bold: true),
            option(
              'Left to right',
              !rtl,
              () => r.appearance((s) => s.setDirection(false)),
            ),
            option(
              'Right to left',
              rtl,
              () => r.appearance((s) => s.setDirection(true)),
            ),
            gap(18),
            text('Page layout', 20, bold: true),
            option(
              'Single page',
              mode == 'single' || mobile && mode == 'two',
              () => r.appearance((s) => s.setComicLayout('single')),
            ),
            if (!mobile)
              option(
                'Two pages',
                mode == 'two',
                () => r.appearance((s) => s.setComicLayout('two')),
              ),
            option(
              'Scroll',
              mode == 'scroll',
              () => r.appearance((s) => s.setComicLayout('scroll')),
            ),
            gap(12),
            text(
              'Saved for ${series == null || series.isEmpty ? 'this book' : series} on this device.',
              15,
              color: muted,
            ),
          ],
        );
      },
    ),
  );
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
            text('End of issue', 16, color: muted),
            gap(8),
            text(widget.book.title, 26, bold: true, align: TextAlign.center),
            gap(24),
            FutureBuilder(
              future: next,
              builder: (c, s) {
                if (s.connectionState != ConnectionState.done) {
                  return const CircularProgressIndicator();
                }
                final book = s.data?.book;
                if (s.hasError) return text(humanError(s.error!), 16);
                if (book == null) {
                  return text(
                    'This is the last issue in your library.',
                    16,
                    color: muted,
                  );
                }
                return Column(
                  children: [
                    text('Next issue', 16, color: muted),
                    gap(8),
                    text(book.title, 22, align: TextAlign.center),
                    if (s.data!.skipped.isNotEmpty)
                      text(
                        'Missing issues · ${s.data!.skipped.join(", ")}',
                        16,
                        color: muted,
                      ),
                    gap(16),
                    action(
                      'Read next',
                      Icons.arrow_forward,
                      () => widget.close(next: book),
                      primary: true,
                    ),
                  ],
                );
              },
            ),
            gap(16),
            action('Close', Icons.close, widget.close),
          ],
        ),
      ),
    ),
  );
}
