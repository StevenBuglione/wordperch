import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../collection_page.dart';
import '../collections/shelf_index.dart';
import '../library_session.dart';
import '../search/library_find.dart';
import '../shelves.dart';
import '../watch/open.dart';
import 'find_field.dart';
import 'room.dart';

VoidCallback? firstFound(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  LibraryFound found,
) {
  final sought = found.term.toLowerCase();
  VoidCallback group(CollectionRef one) =>
      () => unawaited(showGroup(context, session, open, one.type, one.id));
  final named = found.books
      .where((book) => book.title.toLowerCase().startsWith(sought))
      .firstOrNull;
  if (named != null) return () => open(named);
  final whole = found.authors.firstOrNull ?? found.series.firstOrNull;
  if (whole != null) return group(whole);
  if (found.collections.firstOrNull case final shelf?) {
    return () => openShelf(
      context,
      session,
      open,
      shelf.id,
      shelf.name,
      list: shelf.list,
    );
  }
  if (found.films.firstOrNull case final film? when found.books.isEmpty) {
    return () => unawaited(openFilm(context, session, film, open));
  }
  final book = found.books.firstOrNull;
  return book == null ? null : () => open(book);
}

class WideFind extends StatelessWidget {
  const WideFind(this.find, this.hint, {super.key});
  final LibraryFind find;
  final String hint;

  static const _widest = 420.0;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.symmetric(horizontal: WideRoom.sideOf(context)),
    child: Align(
      alignment: AlignmentDirectional.centerEnd,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: _widest),
        child: FindField(
          hint,
          field: find.input,
          glass: false,
          changed: find.type,
          entered: () => find.type(find.input.text, now: true),
        ),
      ),
    ),
  );
}
