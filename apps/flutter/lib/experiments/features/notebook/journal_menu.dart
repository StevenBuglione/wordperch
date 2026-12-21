import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import 'journal.dart';
import 'note.dart';

class JournalMenu {
  JournalMenu(this.context, this.library, this.refresh);
  final BuildContext context;
  final Journal library;
  final VoidCallback refresh;

  void name(String actionName, String hint, ValueChanged<String> done) {
    var value = '';
    unawaited(
      sheet(
        context,
        actionName,
        Column(
          children: [
            TextField(
              autofocus: true,
              decoration: InputDecoration(hintText: hint),
              onChanged: (v) => value = v,
              onSubmitted: (s) {
                if (s.trim().isEmpty) return;
                Navigator.pop(context);
                done(s.trim());
                refresh();
              },
            ),
            gap(15),
            action('Save', Icons.check, () {
              if (value.trim().isEmpty) return;
              Navigator.pop(context);
              done(value.trim());
              refresh();
            }, primary: true),
          ],
        ),
      ),
    );
  }

  void scopes() => sheet(
    context,
    'Books & topics',
    Column(
      children: [
        for (final (scope, icon) in [
          (Shelf.all, Icons.library_books_outlined),
          (Shelf.inbox, Icons.inbox_outlined),
          (Shelf.favorite, Icons.star_outline),
          (Shelf.recent, Icons.history),
          (Shelf.source, Icons.format_quote),
        ])
          option(
            context,
            scope.label,
            icon,
            () {
              library.choose(scope);
              refresh();
            },
            selected:
                library.filter.shelf == scope && library.filter.facets.isEmpty,
          ),
        const Divider(),
        for (final (facet, title, icon) in [
          (Facet.book, 'Book', Icons.menu_book),
          (Facet.topic, 'Topic', Icons.tag),
          (Facet.folder, 'Folder', Icons.folder_outlined),
          (Facet.series, 'Series', Icons.collections_bookmark_outlined),
          (Facet.device, 'Device', Icons.devices),
        ])
          if (library.options(facet).isNotEmpty)
            option(
              context,
              library.filter.facets[facet] ?? title,
              icon,
              () => sheet(
                context,
                title,
                Column(
                  children: [
                    for (final value in library.options(facet))
                      option(context, value, icon, () {
                        library.toggle(facet, value);
                        refresh();
                      }, selected: library.filter.facets[facet] == value),
                  ],
                ),
              ),
              selected: library.filter.facets.containsKey(facet),
            ),
        for (final group in library.groups.keys)
          option(context, group, Icons.collections_bookmark_outlined, () {
            library.choose(Shelf.group, group);
            refresh();
          }, selected: library.filter.collection == group),
        for (final e in library.saved.entries)
          option(context, e.key, Icons.saved_search, () {
            library.filter = e.value;
            refresh();
          }, selected: library.filter == e.value),
        if (library.filtering)
          option(context, 'Save search', Icons.bookmark_add_outlined, save),
        const Divider(),
        option(
          context,
          'Highlights',
          Icons.highlight,
          () => context.read<AppNavigation>().go(Destination.highlights),
        ),
        option(
          context,
          'Saved study',
          Icons.bookmark_outline,
          () => context.read<AppNavigation>().go(Destination.savedView),
        ),
      ],
    ),
  );
  void save() => name('Save search', 'Search name', library.save);
  void collect(Iterable<Note> items) {
    final pages = items.toList();
    void save(String label) {
      library.collect(label, pages);
      library.choose(Shelf.group, label);
    }

    void add() => name('New collection', 'Collection name', save);
    if (library.groups.isEmpty) {
      add();
      return;
    }
    unawaited(
      sheet(
        context,
        'Add to collection',
        Column(
          children: [
            option(context, 'New collection', Icons.add, add),
            for (final label in library.groups.keys)
              option(context, label, Icons.folder_outlined, () {
                save(label);
                refresh();
              }),
          ],
        ),
      ),
    );
  }
}
