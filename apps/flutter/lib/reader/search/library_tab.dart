import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../ui/adaptive.dart';
import '../adding/above.dart';
import '../adding/desk.dart';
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
                  ? _PhoneLibrary(session, open, read)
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

class _PhoneLibrary extends StatelessWidget {
  const _PhoneLibrary(this.session, this.open, this.read);
  final LibrarySession session;
  final BookAction open, read;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (context, _) {
      final queue = session.adding;
      if (queue == null) return FrontLibrary(session, open, read: read);
      final desk = AddingDesk(session, queue, open, read);
      return ListenableBuilder(
        listenable: queue,
        builder: (context, _) {
          final cards = queue.cards;
          return FrontLibrary(
            session,
            open,
            read: read,
            above: cards.isEmpty ? null : ArrivalsAbove(desk, cards),
            add: queue.mayAdd ? () => desk.add(context) : null,
          );
        },
      );
    },
  );
}
