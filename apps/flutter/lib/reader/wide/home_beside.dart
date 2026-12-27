import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../ui/adaptive.dart';
import '../front/book_shelf.dart';
import '../front/parts.dart';
import '../front/reading_length.dart';
import '../library_session.dart';
import '../loan_actions.dart';
import '../shelves.dart';

typedef BesidePart = ({
  String id,
  String title,
  List<CatalogBook> books,
  VoidCallback? all,
});

class HomeBeside extends StatelessWidget {
  const HomeBeside(this.session, this.parts, this.open, {super.key});
  final LibrarySession session;
  final List<BesidePart> parts;
  final BookAction open;

  static const from = 1040.0, width = 284.0, most = 3;
  static const _able = ['also', 'series', 'upnext', 'borrowed'];

  static bool fits(BuildContext context) =>
      !displayOf(context).short &&
      MediaQuery.sizeOf(context).width >=
          from * MediaQuery.textScalerOf(context).scale(17) / 17;

  static List<BesidePart> choose(
    Discovery home,
    Iterable<String> order, {
    required String Function(String id) title,
    required VoidCallback Function(String id, List<CatalogBook> books) all,
  }) {
    var room = most;
    final parts = <BesidePart>[];
    for (final id in _able) {
      if (room <= 0 || parts.length == 2 || !order.contains(id)) continue;
      final books = [
        for (final row in home.groups[id] ?? const <BookRow>[]) ...row.books,
      ];
      if (books.isEmpty) continue;
      final shown = books.take(room).toList();
      parts.add((
        id: id,
        title: title(id),
        books: shown,
        all: shown.length < books.length ? all(id, books) : null,
      ));
      room -= shown.length;
    }
    return parts;
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final (i, part) in parts.indexed) ...[
        if (i > 0) const SizedBox(height: 22),
        FrontHeading(part.title, open: part.all),
        for (final book in part.books)
          ShelfRow(
            session,
            book,
            open,
            standing:
                loanStanding(context, book) ?? placeStanding(context, book),
            last: book == part.books.last,
            under: true,
          ),
      ],
    ],
  );
}
