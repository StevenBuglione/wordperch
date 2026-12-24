import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/top_row.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'empty_shelf.dart';
import 'home_page.dart';

import 'library_parts.dart';
import 'pieces.dart';

class FrontLibrary extends StatelessWidget {
  const FrontLibrary({
    this.size = LibrarySize.usual,
    this.scroll,
    this.above,
    this.add,
    super.key,
  });
  final Widget? above;
  final VoidCallback? add;
  final LibrarySize size;
  final ScrollController? scroll;

  List<Widget> get _sections => switch (size) {
    LibrarySize.empty => [
      EmptyShelf(
        note: add == null
            ? null
            : 'Add the files you have, or connect a library that has them.',
      ),
    ],
    LibrarySize.tiny => const [
      SizedBox(height: 18),
      _CoverGrid([riverGate, callWild, wallpaper], across: 2),
    ],
    LibrarySize.usual => const [
      SizedBox(height: 10),
      ShelfTiles(),
      SizedBox(height: 42),
      SeriesPiles(),
      SizedBox(height: 40),
      CollectionRows(),
      SizedBox(height: 40),
      AuthorRows(),
      SizedBox(height: 40),
      Heading('All 214 books', why: 'Newest first', more: true),
      _CoverGrid(frontBooks),
    ],
  };

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: LibraryTop('Library', menu: size == LibrarySize.usual, add: add),
    (context, status) => ListView(
      controller: scroll,
      clipBehavior: Clip.none,
      padding: EdgeInsets.only(
        top: status,
        bottom: PhoneChrome.clearanceOf(context) + 24,
      ),
      children: [?above, ..._sections],
    ),
  );
}

class LibraryTop extends StatelessWidget {
  const LibraryTop(
    this.title, {
    this.menu = true,
    this.byTitle = false,
    this.add,
    super.key,
  });
  final String title;
  final bool menu, byTitle;
  final VoidCallback? add;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 6, 18, 3),
    child: TopRow(
      title,
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 10,
        children: [
          if (add case final adds?)
            GlassSurface(
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  circle('Add books', Icons.add, adds, flat: true),
                  if (menu) SortButton(byTitle: byTitle, joined: true),
                ],
              ),
            )
          else if (menu)
            SortButton(byTitle: byTitle),
          ?PhoneChrome.accountOf(context),
        ],
      ),
    ),
  );
}

enum ShelfChoice { newest, recent, title, author, length, covers, list }

class SortButton extends StatelessWidget {
  const SortButton({this.byTitle = false, this.joined = false, super.key});
  final bool byTitle, joined;

  @override
  Widget build(BuildContext context) => GlassMenuButton<ShelfChoice>(
    label: 'Sort and view',
    choose: (_) {},
    items: [
      GlassMenuItem(
        ShelfChoice.covers,
        'Covers',
        Icons.grid_view_outlined,
        checked: !byTitle,
      ),
      GlassMenuItem(
        ShelfChoice.list,
        'List',
        Icons.format_list_bulleted,
        checked: byTitle,
      ),
      null,
      GlassMenuItem(
        ShelfChoice.newest,
        'Newest first',
        null,
        checked: !byTitle,
      ),
      const GlassMenuItem(
        ShelfChoice.recent,
        'Last opened',
        null,
        checked: false,
      ),
      GlassMenuItem(ShelfChoice.title, 'Title', null, checked: byTitle),
      const GlassMenuItem(ShelfChoice.author, 'Author', null, checked: false),
      const GlassMenuItem(
        ShelfChoice.length,
        'Shortest first',
        null,
        checked: false,
      ),
    ],
    child: joined ? _face(context) : GlassSurface(child: _face(context)),
  );

  Widget _face(BuildContext context) => SizedBox.square(
    dimension: 44,
    child: Center(
      child: WpGlyph(Icons.tune, size: 22, color: Tones.of(context).ink),
    ),
  );
}

class _CoverGrid extends StatelessWidget {
  const _CoverGrid(this.books, {this.across = 3});
  final List<FrontBook> books;
  final int across;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: LayoutBuilder(
      builder: (context, box) {
        final cell = (box.maxWidth - 18 * (across - 1)) / across;
        return Column(
          spacing: across == 2 ? 28 : 22,
          children: [
            for (var row = 0; row < books.length; row += across)
              Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                spacing: 18,
                children: [
                  for (final book in books.skip(row).take(across))
                    SizedBox(
                      width: cell,
                      child: GridBook(book, cell, named: across == 2),
                    ),
                ],
              ),
          ],
        );
      },
    ),
  );
}

class GridBook extends StatelessWidget {
  const GridBook(this.book, this.cell, {this.named = false, super.key});
  final FrontBook book;
  final double cell;
  final bool named;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      CoverButton(book, cell * 1.5, widest: cell),
      gap(8),
      if (named) ...[
        text(book.title, 15, lines: 2, tracking: -.2, height: 1.2),
        gap(1),
      ],
      SizedBox(
        height: MediaQuery.textScalerOf(context).scale(13) * 1.3,
        child: book.state == Shelved.reading
            ? Center(child: PlaceLine(book.percent))
            : text(
                named
                    ? book.author
                    : book.state == Shelved.finished
                    ? 'Finished'
                    : spell(book.minutes),
                13,
                lines: 1,
                color: quiet(context),
              ),
      ),
    ],
  );
}
