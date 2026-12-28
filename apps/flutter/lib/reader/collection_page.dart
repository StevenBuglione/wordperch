import 'package:material_ui/material_ui.dart';

import '../data/browse.dart';
import 'collection_chrome.dart';
import 'components.dart';
import 'front/group_page.dart';
import 'library_session.dart';
import 'shelves.dart';
import 'swiped_page.dart';
import 'tab_places.dart';

Future<void> showGroup(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  GroupType type,
  String id, {
  ReaderLocation? restored,
  WidgetBuilder? bar,
}) {
  final d = displayOf(context);
  final content = Builder(
    builder: (context) {
      return FrontGroup(session, open, type, id);
    },
  );
  final page = CollectionDock.browse(context, content, bar: bar);
  final location = restored ?? ReaderLocation(['shelf', type.name, id]);

  if (!d.mobile || restored != null) {
    return showPage<void>(context, page, location: location);
  }
  final staying = StayingPage(page);
  return Navigator.of(context).push<void>(
    SwipedRoute(
      still: MediaQuery.disableAnimationsOf(context),
      settings: RouteSettings(arguments: location),
      allowSnapshotting: false,
      builder: (_) => staying,
    ),
  );
}
