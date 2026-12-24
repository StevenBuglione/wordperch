import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/phone_chrome.dart';
import '../../reader/search/phone_header.dart';
import 'books.dart';
import 'empty_shelf.dart';
import 'home_page.dart';
import 'jackets.dart';
import 'pieces.dart';
import 'search_results.dart';

class FrontSearch extends StatefulWidget {
  const FrontSearch({
    this.query = '',
    this.size = LibrarySize.usual,
    this.authors = false,
    super.key,
  });
  final bool authors;
  final String query;
  final LibrarySize size;

  @override
  State<FrontSearch> createState() => _FrontSearchState();
}

class _FrontSearchState extends State<FrontSearch> {
  late final words = TextEditingController(text: widget.query);

  @override
  void dispose() {
    words.dispose();
    super.dispose();
  }

  Widget get _body => switch ((widget.size, widget.query)) {
    (LibrarySize.empty, _) => const EmptyShelf(),
    (LibrarySize.tiny, _) => const SeatedPair([
      riverGate,
      callWild,
      wallpaper,
    ], title: 'On your shelf'),
    _ when widget.authors => AuthorsFound(widget.query),
    (_, '') => const _Start(),
    (_, 'orchard') => const OrchardResults(),
    _ => const PlainAnswer(),
  };

  @override
  Widget build(BuildContext context) => PhoneSearchView(
    controller: words,
    account: PhoneChrome.accountOf(context) ?? const SizedBox.shrink(),
    back: () {},
    edit: (_) {},
    submit: (_) {},
    inset: pageEdge,
    results: SliverToBoxAdapter(child: _body),
  );
}

class _Start extends StatelessWidget {
  const _Start();

  static const _tiles = [
    ('Mysteries', '31', blueRoom),
    ('Under two hours', '18', wallpaper),
    ('Mae Linden', '6', lastLight),
    ('Unread classics', '42', innocence),
    ('The Orchard Books', '3', nightOrchard),
    ('Travel', '11', lemon),
    ('Nature', '8', fieldBook),
    ('Long and unread', '27', moby),
  ];

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const Heading('Recent'),
      const _Recents(),
      gap(38),
      const Heading('Browse your library'),
      TilePairs([
        for (final (name, count, book) in _tiles)
          _BrowseTile(name, count, book),
      ]),
    ],
  );
}

class _Recents extends StatelessWidget {
  const _Recents();

  static const _items = [
    ('Dracula', 'Book', [dracula]),
    ('Mae Linden', 'Author', [riverGate, lastLight]),
    ('Altitude', 'Book', [altitude]),
    ('The Harbour Novels', 'Series', [riverGate, lastLight, blueRoom]),
  ];

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 18,
      children: [
        for (final (name, kind, books) in _items)
          Press(
            '$name, $kind',
            () {},
            SizedBox(
              width: 96,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  CoverPile(books, 104),
                  gap(9),
                  text(name, 15, lines: 1, tracking: -.2),
                  text(kind, 13, color: quiet(context)),
                ],
              ),
            ),
            radius: 8,
          ),
      ],
    ),
  );
}

class _BrowseTile extends StatelessWidget {
  const _BrowseTile(this.name, this.count, this.book);
  final String name, count;
  final FrontBook book;

  @override
  Widget build(BuildContext context) => Panel(
    name: '$name, $count books',
    radius: 20,
    fill: JacketScope.tint(context, book),
    padding: const EdgeInsets.fromLTRB(15, 13, 13, 13),
    child: SizedBox(
      height: tileHeight(context, 98),
      child: Stack(
        children: [
          SizedBox(
            width: double.infinity,
            child: text(
              name,
              17,
              weight: FontWeight.w600,
              height: 1.16,
              tracking: -.4,
            ),
          ),
          Align(
            alignment: Alignment.bottomLeft,
            child: text(count, 15, color: quietOnTint(context), height: 1),
          ),
          Align(alignment: Alignment.bottomRight, child: SeatedCover(book, 74)),
        ],
      ),
    ),
  );
}
