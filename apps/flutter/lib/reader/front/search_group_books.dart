import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'book_shelf.dart';
import 'series_order.dart';

class FoundGroupBooks extends StatefulWidget {
  const FoundGroupBooks(
    this.session,
    this.group,
    this.open,
    this.all,
    this.known, {
    super.key,
  });
  final LibrarySession session;
  final CollectionRef group;
  final BookAction open;
  final VoidCallback all;
  final List<CatalogBook> known;

  static const most = 6;

  static List<CatalogBook> inOrder(
    CollectionDetail detail,
    List<String> readingOrder,
  ) {
    if (detail.type == GroupType.series) return SeriesOrder.of(detail).front;
    int rank(CatalogBook book) {
      final at = readingOrder.indexOf(book.id);
      return switch (book.status) {
        'reading' => at < 0 ? 900 : at,
        'finished' => 2000,
        _ => 1000,
      };
    }

    final books = detail.books.indexed.toList()
      ..sort((a, b) {
        final by = rank(a.$2).compareTo(rank(b.$2));
        return by == 0 ? a.$1.compareTo(b.$1) : by;
      });
    return [for (final (_, book) in books) book];
  }

  @override
  State<FoundGroupBooks> createState() => _FoundGroupBooksState();
}

class _FoundGroupBooksState extends State<FoundGroupBooks> {
  late final Future<CollectionDetail> _detail = widget.session.browse.group(
    widget.group.type,
    widget.group.id,
    language: Localizations.localeOf(context).languageCode,
  );

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: _detail,
    builder: (context, found) {
      final detail = found.data;
      if (detail == null && !found.hasError) {
        final rows = (widget.group.count ?? 0).clamp(0, FoundGroupBooks.most);
        return SizedBox(height: 10 + rows * 86);
      }
      final books = detail == null
          ? widget.known
          : FoundGroupBooks.inOrder(detail, widget.session.readingOrder);
      final shown = books.take(FoundGroupBooks.most).toList();
      final more = books.length > shown.length;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          gap(10),
          for (final book in shown)
            ShelfRow(
              widget.session,
              book,
              widget.open,
              linked: true,
              last: !more && book == shown.last,
            ),
          if (more)
            MoreFound(
              context.words.libraryAllBooksCount(books.length, books.length),
              widget.all,
            ),
        ],
      );
    },
  );
}

class MoreFound extends StatelessWidget {
  const MoreFound(this.label, this.run, {super.key});
  final String label;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    Container(
      width: double.infinity,
      constraints: const BoxConstraints(minHeight: 48),
      padding: const EdgeInsets.symmetric(
        horizontal: UiEdge.page,
        vertical: 10,
      ),
      child: text(
        label,
        PhoneText.body.size,
        color: Tones.of(context).accent,
        tracking: -.3,
      ),
    ),
    radius: UiCorner.cell,
    grow: false,
  );
}
