import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../artwork.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'order_rows.dart';

class Arrange extends StatelessWidget {
  const Arrange(
    this.session, {
    super.key,
    this.upNext = false,
    this.collection,
  });
  final LibrarySession session;
  final bool upNext;
  final String? collection;

  Future<List<OrderEntry>> _fetch(int wpm) async {
    final id = collection;
    if (!upNext && id == null) {
      final data = await session.shelves.shelves();
      return [
        for (final row in items(data, 'mine'))
          (id: row['id'] as String, name: row['name'] as String, book: null),
      ];
    }
    final books = upNext
        ? (await Discovery.load(session.api)).upNext
        : await session.shelves.allBooks(id!, wpm);
    return [for (final b in books) (id: b.id, name: b.title, book: b)];
  }

  Future<List<OrderEntry>> _without(
    OrderEntry entry,
    List<OrderEntry> rows,
  ) async {
    if (upNext) {
      await session.browse.change(entry.id, 'next', false);
    } else {
      await session.shelves.change(collection!, entry.id, remove: true);
    }
    session.refresh();
    return rows.where((r) => r.id != entry.id).toList();
  }

  @override
  Widget build(BuildContext context) {
    final pace = StyleScope.pace(context).wpm;
    return AccountPanel<List<OrderEntry>>(
      upNext
          ? context.words.libraryUpNext
          : collection == null
          ? context.words.libraryShelfArrangeShelves
          : context.words.libraryShelfArrange,
      () => _fetch(pace),
      (context, rows, update) {
        if (rows.isEmpty) {
          return Notice(
            upNext
                ? context.words.clientNothingUpNextChooseReadNextFrom
                : context.words.clientNothingToArrange,
          );
        }
        if (displayOf(context).mobile) {
          return OrderRows(
            session,
            rows,
            (next) => update(() async {
              await session.shelves.order(
                [for (final row in next) row.id],
                shelf: collection,
                upNext: upNext,
              );
              session.refresh();
              return next;
            }),
            remove: (entry) => update(() => _without(entry, rows)),
          );
        }
        return ListView.builder(
          padding: flowInsets(context, EdgeInsets.zero),
          itemCount: rows.length,
          itemBuilder: (context, i) {
            final entry = rows[i];
            void move(int delta) => update(() async {
              final next = rows.toList();
              next.insert(i + delta, next.removeAt(i));
              await session.shelves.order(
                next.map((r) => r.id).toList(),
                shelf: collection,
                upNext: upNext,
              );
              session.refresh();
              return next;
            });
            void remove() => update(() => _without(entry, rows));
            return Padding(
              key: ValueKey(entry.id),
              padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 10),
              child: Row(
                children: [
                  Text('${i + 1}  '),
                  if (entry.book != null &&
                      MediaQuery.sizeOf(context).width >= 380)
                    Padding(
                      padding: const EdgeInsets.only(right: 12),
                      child: BookCover(session, entry.book!, 60),
                    ),
                  Expanded(
                    child: Text(
                      entry.name,
                      style: TextStyle(fontSize: onPhone(context, 17, 16)),
                    ),
                  ),
                  IconButton(
                    tooltip: context.words.adminLibraryMoveUp(entry.name),
                    onPressed: i == 0 ? null : () => move(-1),
                    icon: const WpGlyph(Icons.expand_less),
                  ),
                  IconButton(
                    tooltip: context.words.adminLibraryMoveDown(entry.name),
                    onPressed: i == rows.length - 1 ? null : () => move(1),
                    icon: const WpGlyph(Icons.expand_more),
                  ),
                  if (entry.book != null)
                    IconButton(
                      tooltip: context.words.adminRemoveNamed(entry.name),
                      onPressed: remove,
                      icon: const WpGlyph(Icons.close),
                    ),
                ],
              ),
            );
          },
        );
      },
    );
  }
}
