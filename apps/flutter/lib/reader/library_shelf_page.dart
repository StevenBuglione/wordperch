import 'package:material_ui/material_ui.dart';

import 'collection_chrome.dart';
import 'components.dart';
import 'library_grid.dart';
import 'library_session.dart';
import 'navigation.dart';
import 'shelves.dart';

const libraryShelves = {
  'all',
  'reading',
  'unread',
  'finished',
  'listening',
  'saved',
  'lists',
  'shelves',
};

Future<void> showLibraryShelf(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  String shelf, {
  BookAction? read,
  WidgetBuilder? bar,
}) => showPage<void>(
  context,
  CollectionDock.browse(
    context,
    LibraryGrid.only(session, open, shelf, read: read),
    bar: bar,
  ),
  location: ReaderLocation([
    'library',
    shelf,
  ], shelf == 'all' ? 'Books' : shelf),
);
