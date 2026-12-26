import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/offline/platform_store.dart';
import '../data/offline/saved_books.dart';
import '../data/offline/saved_copy.dart';
import '../data/offline/storage.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'download_controls.dart';
import 'front/book_shelf.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'reading_page.dart';

typedef OfflineLibrary = ({String reader, List<SavedEntry> books});
Future<OfflineLibrary?> offlineLibrary(Api api) async {
  if (api.isDisplay) return null;
  final store = platformStore();
  if (store == null) return null;
  try {
    final id = await lastReader(store, api.server);
    if (id == null) return null;
    final books = await SavedBooks(
      store,
      platformFiles(),
      ownerKey(api.server, id, display: false),
    ).list();
    return books.isEmpty ? null : (reader: id, books: books);
  } on Object catch (_) {
    return null;
  }
}

class _Disconnected extends http.BaseClient {
  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async =>
      throw http.ClientException('Offline');
}

class OfflineHome extends StatefulWidget {
  const OfflineHome(this.server, this.library, this.retry, {super.key});
  final Uri server;
  final OfflineLibrary library;
  final VoidCallback retry;
  @override
  State<OfflineHome> createState() => _OfflineHome();
}

class _OfflineHome extends State<OfflineHome> {
  late final local = Api(widget.server, client: _Disconnected());
  late final session = LibrarySession(
    Access(local, browser: false),
    ReaderIdentity.fromJson({
      'id': widget.library.reader,
      'role': 'reader',
      'name': '',
      'permissions': {'download': false, 'intelligence': false},
    }),
    offline: true,
  );
  @override
  void initState() {
    super.initState();
    session.resumePending((value) {
      if (mounted) toast(context, value);
    });
  }

  @override
  void dispose() {
    session.dispose();
    local.close();
    super.dispose();
  }

  Future<void> read(CatalogBook book) async {
    CatalogBook? next = book;
    while (mounted && next != null) {
      next = await showPage<CatalogBook>(
        context,
        ReadingPage(session, next, null),
      );
    }
  }

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.topCenter,
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 680),
      child: ListView(
        padding: EdgeInsets.fromLTRB(
          onPhone(context, UiEdge.page, 24),
          48 + MediaQuery.paddingOf(context).top,
          onPhone(context, UiEdge.page, 24),
          48 + MediaQuery.paddingOf(context).bottom,
        ),
        children: [
          const WpGlyph(Icons.cloud_off, size: 42),
          const SizedBox(height: 16),
          Text(
            context.words.libraryHomeCantReach,
            style: Theme.of(context).textTheme.headlineSmall,
            textAlign: TextAlign.center,
          ),
          const SizedBox(height: 12),
          Text(
            context.words.libraryHomeOfflineNote,
            textAlign: TextAlign.center,
          ),
          const SizedBox(height: 18),
          Center(
            child: FilledButton(
              onPressed: widget.retry,
              child: Text(context.words.commonTryAgain),
            ),
          ),
          const SizedBox(height: 32),
          Text(
            context.words.libraryHomeSavedHere,
            style: Theme.of(context).textTheme.titleLarge,
          ),
          for (final (i, e) in widget.library.books.indexed)
            Press(
              '${e.book.title}, ${entryLabel(e)}',
              () => read(e.book),
              ShelfLine(
                session,
                e.book,
                standing: sizeLabel(e.bytes),
                last: i == widget.library.books.length - 1,
                edge: 0,
              ),
              radius: UiCorner.cell,
              grow: false,
            ),
        ],
      ),
    ),
  );
}
