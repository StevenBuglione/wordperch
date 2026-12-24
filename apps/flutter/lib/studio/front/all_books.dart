import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'books.dart';
import 'letter_rail.dart';
import 'library_page.dart';
import 'pieces.dart';

class FrontAllBooks extends StatelessWidget {
  const FrontAllBooks({this.scroll, super.key});
  final ScrollController? scroll;

  static Map<String, List<FrontBook>> get _groups {
    final sorted = [...frontBooks]
      ..sort((a, b) => titleOrder(a.title).compareTo(titleOrder(b.title)));
    final groups = <String, List<FrontBook>>{};
    for (final book in sorted) {
      (groups[titleOrder(book.title)[0]] ??= []).add(book);
    }
    return groups;
  }

  @override
  Widget build(BuildContext context) => LetteredList(
    heading: const LibraryTop('All Books', byTitle: true),
    scroll: scroll,
    railTop: 150,
    lead: [
      Padding(
        padding: const EdgeInsets.fromLTRB(pageEdge, 0, pageEdge, 0),
        child: text('5,012 books', 15, color: quiet(context)),
      ),
    ],
    groups: {
      for (final MapEntry(:key, :value) in _groups.entries)
        key: [
          for (final (i, book) in value.indexed)
            Padding(
              padding: const EdgeInsetsDirectional.only(end: 14),
              child: BookRowTile(
                book,
                trailing: switch (book.state) {
                  Shelved.reading => '${book.percent}%',
                  Shelved.finished => 'Finished',
                  Shelved.unread => spell(book.minutes),
                },
                last: i == value.length - 1,
              ),
            ),
        ],
    },
  );
}
