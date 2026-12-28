import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/discovery.dart';
import '../../domain/shelf_draft.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../front/couch/shelf_page.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import '../wide/column.dart';
import 'arrange.dart';
import 'shelf_editor.dart';
import 'shelf_page.dart';
import 'shelf_words.dart';

void openShelf(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  String id,
  String title, {
  bool list = false,
}) {
  if (displayOf(context).couch) {
    return openCouchShelf(context, session, open, id, title, list: list);
  }
  unawaited(
    showPage<void>(
      context,
      CollectionDock.browse(
        context,
        ShelfPageView(session, open, id, title, list: list),
      ),
      location: ReaderLocation([
        'shelf',
        list ? 'list' : 'shelf',
        id,
        title,
      ], title),
    ),
  );
}

class ShelfIndex extends StatelessWidget {
  const ShelfIndex(
    this.session,
    this.open,
    this.result, {
    required this.lists,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final Json result;
  final bool lists;
  @override
  Widget build(BuildContext context) {
    final mine = items(result, 'mine'), shared = items(result, 'shared');
    final libraries = {
      for (final row in items(result, 'libraries'))
        row['id'] as String: row['name'] as String,
    };
    final d = displayOf(context);
    final tv = session.api.isDisplay;
    const inside = EdgeInsets.symmetric(horizontal: UiEdge.page);
    const corner = BorderRadius.all(Radius.circular(UiCorner.cell));
    Future<void> create(bool smart) async {
      final row = await showPage<Json>(
        context,
        CollectionDock.beside(context, ShelfEditor(session, smart)),
      );
      if (row != null && context.mounted) {
        openShelf(
          context,
          session,
          open,
          row['id'] as String,
          row['name'] as String,
        );
      }
    }

    Widget tile(Json row) {
      final id = providerId(row['id']);
      final title = row[lists ? 'title' : 'name'] as String;
      final n = row[lists ? 'count' : 'books'];
      final meta = [
        if (row['kind'] == 'smart')
          context.words.libraryShelfSmartMeta(
            shelfRules(
              context.words,
              ShelfDraft(true, original: row),
              libraries,
            ),
          ),
        if (n case final int n) context.words.settingsBooks(n, n),
        if (row['owner'] != null)
          context.words.libraryShelfSharedBy(row['owner'])
        else if (row['shared'] == true)
          context.words.libraryShelfSharedHousehold,
        if (row['home'] == true) context.words.libraryShelfOnHome,
      ].join(' · ');
      return ListTile(
        contentPadding: d.roomy ? inside : null,
        shape: d.roomy
            ? const RoundedRectangleBorder(borderRadius: corner)
            : null,
        title: Text(
          title,
          style: TextStyle(fontSize: d.couch ? 26 : onPhone(context, 17, 18)),
        ),
        subtitle: Text(
          meta,
          style: TextStyle(fontSize: d.couch ? 20 : onPhone(context, 13, 14)),
        ),
        trailing: const WpGlyph(Icons.chevron_right),
        onTap: () => openShelf(context, session, open, id, title, list: lists),
      );
    }

    final none = lists
        ? context.words.clientNoReadingListsYet
        : tv
        ? context.words.libraryShelfNoneTv
        : context.words.libraryShelfNoneNote;
    return SliverPadding(
      padding: d.roomy
          ? WideColumn.rows(context).add(const EdgeInsets.only(bottom: 40))
          : EdgeInsets.fromLTRB(d.inset, 0, d.inset, 40),
      sliver: SliverList.list(
        children: [
          if (!tv && !lists)
            Padding(
              padding: d.roomy
                  ? inside + const EdgeInsets.only(bottom: 12)
                  : EdgeInsets.zero,
              child: Wrap(
                spacing: 10,
                runSpacing: 8,
                children: [
                  action(
                    context.words.libraryShelfNewCollection,
                    Icons.add,
                    () => create(false),
                  ),
                  action(
                    context.words.libraryShelfNewSmart,
                    Icons.add,
                    () => create(true),
                  ),
                  if (mine.length > 1)
                    action(
                      context.words.libraryShelfArrangeShelves,
                      Icons.swap_vert,
                      () => showPage<void>(
                        context,
                        CollectionDock.beside(context, Arrange(session)),
                      ),
                    ),
                ],
              ),
            ),
          if (mine.isEmpty && shared.isEmpty)
            Padding(
              padding: d.roomy
                  ? inside + const EdgeInsets.only(top: 12)
                  : const EdgeInsets.only(top: 24),
              child: d.roomy
                  ? Semantics(
                      liveRegion: true,
                      child: text(
                        none,
                        18,
                        color: muted,
                        phone: PhoneText.body,
                      ),
                    )
                  : Notice(none),
            ),
          for (final row in mine) tile(row),
          if (shared.isNotEmpty) ...[
            gap(20),
            Padding(
              padding: d.roomy ? inside : EdgeInsets.zero,
              child: text(
                context.words.libraryShelfSharedWithYou,
                d.couch ? 26 : 19,
                bold: true,
                phone: PhoneText.body,
              ),
            ),
            for (final row in shared) tile(row),
          ],
        ],
      ),
    );
  }
}
