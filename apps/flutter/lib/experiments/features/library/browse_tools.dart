import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import 'covers.dart';
import 'home.dart';

class BrowseTools extends StatefulWidget {
  const BrowseTools(this.d, this.page, {super.key, this.collection});
  final Display d;
  final Destination page;
  final String? collection;
  @override
  State<BrowseTools> createState() => _BrowseToolsState();
}

class _BrowseToolsState extends State<BrowseTools> {
  int genre = 0;
  bool savedOnly = false;
  late final nav = context.read<AppNavigation>();
  Display get d => widget.d;
  bool matches(int id) {
    final genreName = books[id].genre;
    return switch (genre) {
      1 => ['Natural history', 'Travel'].contains(genreName),
      2 => genreName == 'Historical fiction',
      _ => !['Natural history', 'Travel', 'Memoir'].contains(genreName),
    };
  }

  @override
  Widget build(BuildContext context) {
    final prefs = context.watch<ShelfPreferences>();
    if (widget.page == Destination.scan) {
      return ToolPage(
        d,
        'Find a book',
        'A line from the page',
        'Sample scan · Camera off',
        icon: Icons.document_scanner_outlined,
        controls: [
          text('Recognized text', d.meta, color: gold),
          text(
            'Mara traced the tide lines on the map…',
            d.meta * 1.23,
            book: true,
          ),
          ToolRow(
            d,
            books.first.title,
            () => nav.go(Destination.detail, id: 0),
            subtitle: 'Chapter 7 · One close match',
            first: true,
            icon: Icons.menu_book,
          ),
        ],
      );
    }
    if (widget.page == Destination.collection) {
      final title = widget.collection ?? collections.keys.first;
      return ToolPage(
        d,
        'Curated collection',
        title,
        [
          'Stories for the hours after the last light goes out.',
          'Harbours, crossings and the people who wait on shore.',
          'Three journeys into unfamiliar territory.',
        ][collections.keys.toList().indexOf(title)],
        lead: _Titles(d, collections[title]!),
        controls: [
          ToolRow(
            d,
            'Save “$title”',
            () => prefs.update(() {
              if (!prefs.lists.remove(title)) prefs.lists.add(title);
            }),
            checked: prefs.lists.contains(title),
          ),
          ToolRow(
            d,
            'Edit Home',
            () => editHome(context),
            subtitle: 'Change the rows on Home',
            icon: Icons.tune,
          ),
        ],
      );
    }
    final ids = recentBooks
        .where((i) => matches(i) && (!savedOnly || prefs.saved.contains(i)))
        .toList();
    return ToolPage(
      d,
      'Library',
      'Browse by subject',
      'Choose a genre or a tag from your shelves.',
      controls: [
        OptionDial(
          d,
          'Genre',
          const ['Fiction', 'Nature', 'History'],
          genre,
          (i) => setState(() => genre = i),
        ),
        ToolRow(
          d,
          'Saved only',
          () => setState(() => savedOnly = !savedOnly),
          checked: savedOnly,
        ),
        if (ids.isEmpty)
          text('No saved books in this genre.', d.meta, color: muted)
        else
          _Titles(d, ids),
        ToolRow(
          d,
          'Search & sort',
          () => nav.go(Destination.find),
          icon: Icons.search,
        ),
      ],
    );
  }
}

class _Titles extends StatelessWidget {
  const _Titles(this.d, this.ids);
  final Display d;
  final List<int> ids;
  @override
  Widget build(BuildContext context) {
    final w = d.couch
        ? 214.0
        : d.split
        ? 145.0
        : 110.0;
    return SizedBox(
      height: w / .68 + 10,
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        itemCount: ids.length,
        separatorBuilder: (_, _) => gap(14),
        itemBuilder: (_, i) {
          final id = ids[i];
          return Press(
            books[id].title,
            () => context.read<AppNavigation>().go(Destination.detail, id: id),
            Center(child: Jacket(id, w)),
            radius: 10,
          );
        },
      ),
    );
  }
}
