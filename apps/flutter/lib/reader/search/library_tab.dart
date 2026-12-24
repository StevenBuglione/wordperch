import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../ui/adaptive.dart';
import '../front/library_page.dart';
import '../library_grid.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'library_search.dart';
import 'search_route.dart';

class LibraryTab extends StatelessWidget {
  const LibraryTab(
    this.session,
    this.route, {
    super.key,
    required this.open,
    required this.read,
    required this.back,
    required this.close,
    required this.change,
    required this.ask,
    required this.visit,
    this.last,
  });
  final LibrarySession session;
  final SearchRoute route;
  final BookAction open, read;
  final VoidCallback back, close;
  final ValueChanged<String> change;
  final CatalogBook? last;
  final void Function(CatalogBook? book, String? question) ask;
  final void Function(
    CatalogBook book,
    String? href,
    String? quote,
    String? person,
  )
  visit;
  @override
  Widget build(BuildContext context) => IndexedStack(
    index: route.searching ? 1 : 0,
    children: [
      if (route.keepGrid)
        ExcludeFocus(
          excluding: route.searching,
          child: TickerMode(
            enabled: !route.searching,
            child: HeroMode(
              enabled: !route.searching,
              child: displayOf(context).mobile && !displayOf(context).short
                  ? FrontLibrary(session, open, read: read)
                  : LibraryGrid(session, open, read: read),
            ),
          ),
        )
      else
        const SizedBox.shrink(),
      if (route.query case final query?)
        LibrarySearch(
          session,
          open,
          key: ValueKey(route.revision),
          initial: query,
          back: back,
          close: close,
          change: change,
          last: last,
          ask: ask,
          visit: visit,
        ),
    ],
  );
}
