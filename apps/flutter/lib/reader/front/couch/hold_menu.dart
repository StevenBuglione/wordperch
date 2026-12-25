import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../ui/glass_menu.dart';
import '../../book_actions.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import 'hold_hint.dart';

Future<void> showHoldMenu(
  BuildContext cell,
  LibrarySession session,
  CatalogBook book,
  BookAction open,
) async {
  if (session.offline) return open(book);
  HoldHint.learned(cell);
  final chosen = await showGlassPopover<Object>(
    cell,
    dismiss: cell.words.commonClose,
    origin: AlignmentDirectional.topStart,
    width: 560,
    builder: (_) => BookActions(session, book, compact: true, preview: true),
  );
  if (!cell.mounted) return;
  final outcome = await followBookMenu(cell, chosen);
  if (outcome == BookMenuResult.about) open(book);
}
