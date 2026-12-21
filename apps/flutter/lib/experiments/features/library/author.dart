import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/rail.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'covers.dart';

class Bibliography {
  Bibliography(this.id);
  final int id;
  String get name => books[id].author;
  late final ids = [
    for (final (i, b) in books.indexed)
      if (b.author == name) i,
  ]..sort((a, b) => books[b].year.compareTo(books[a].year));
  late final series = ids
      .map((i) => books[i].series)
      .whereType<String>()
      .toSet();
  late final shelves = {
    'Books': ids,
    if (series.isNotEmpty)
      'Series': [
        for (final s in series)
          books.indexWhere((b) => b.series == s && b.volume == 1),
      ],
    if (ids.length > 10) ...{
      'Standalone novels': ids
          .where(
            (i) => books[i].series == null && books[i].genre != 'Short stories',
          )
          .toList(),
      'Short stories': ids
          .where((i) => books[i].genre == 'Short stories')
          .toList(),
    },
  };
  List<int> results(String label, String search, int sort) {
    bool match(String? value) =>
        value?.toLowerCase().contains(search.trim().toLowerCase()) ?? false;
    final found = shelves[label]!
        .where((i) => match(books[i].title) || match(books[i].series))
        .toList();
    if (sort == 1) found.sort((a, b) => books[a].year.compareTo(books[b].year));
    if (sort == 2) {
      found.sort((a, b) => books[a].title.compareTo(books[b].title));
    }
    return found;
  }
}

class AuthorPage extends StatelessWidget {
  const AuthorPage(this.d, this.id, {super.key, this.filter});
  final Display d;
  final int id;
  final String? filter;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final bio = Bibliography(id);
    void all(String label) => nav.go(Destination.author, id: id, key: label);
    if (filter != null) return _AllTitles(d, bio, filter!);
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(id),
        ListView(
          padding: EdgeInsets.fromLTRB(
            d.gutter,
            d.top + 64,
            d.gutter,
            d.bottom + 60,
          ),
          children: [
            _Biography(d, bio),
            gap(d.couch ? 36 : 18),
            for (final e in bio.shelves.entries)
              _Works(d, e.key, e.value, () => all(e.key)),
          ],
        ),
        Positioned(
          left: d.gutter,
          right: d.gutter,
          top: d.top + 6,
          child: between([
            circle(
              'Back',
              Icons.chevron_left,
              nav.back,
              size: d.couch ? 68 : 44,
            ),
            circle(
              'Search by title or series',
              Icons.search,
              () => all('Books'),
              size: d.couch ? 68 : 44,
            ),
          ]),
        ),
      ],
    );
  }
}

class _Biography extends StatefulWidget {
  const _Biography(this.d, this.bio);
  final Display d;
  final Bibliography bio;
  @override
  State<_Biography> createState() => _BiographyState();
}

class _BiographyState extends State<_Biography> {
  bool more = false;
  @override
  Widget build(BuildContext context) {
    final d = widget.d, b = widget.bio, count = b.ids.length;
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: d.couch ? 1020 : 630),
        child: Row(
          children: [
            Jacket(
              b.id,
              d.couch
                  ? 192
                  : d.split
                  ? 137
                  : 84,
            ),
            gap(
              d.couch
                  ? 36
                  : d.split
                  ? 30
                  : 16,
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(b.name, d.titleSize, book: true),
                  gap(6),
                  text(
                    count == 1
                        ? '1 book in your library'
                        : '$count books   ·   ${b.series.length} series',
                    d.meta,
                    color: muted,
                  ),
                  gap(6),
                  if (b.name == books.first.author)
                    Press(
                      'About Mae Linden',
                      () => setState(() => more = !more),
                      Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(
                            'Mae Linden writes mysteries set along the coast.${more ? " Her Harbour novels follow two families whose stories meet at a lighthouse and a river gate." : ""}',
                            d.meta * 1.07,
                          ),
                          text(more ? 'Less' : 'More', d.meta, bold: true),
                        ],
                      ),
                      radius: 10,
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Works extends StatelessWidget {
  const _Works(this.d, this.label, this.ids, this.all);
  final Display d;
  final String label;
  final List<int> ids;
  final VoidCallback all;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final series = label == 'Series';
    final width = series
        ? (d.couch
              ? 188.0
              : d.split
              ? 122.0
              : 94.0)
        : (d.couch
              ? 226.0
              : d.wide
              ? 196.0
              : d.split
              ? 156.0
              : 120.0);
    return Rail(
      d,
      label,
      ids.length,
      (index, w) {
        final i = ids[index], b = books[i];
        final caption = b.series ?? b.title;
        return Press(
          series ? caption : b.title,
          () => nav.go(series ? Destination.series : Destination.detail, id: i),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (series)
                Stack(
                  children: [
                    for (int layer = 2; layer >= 0; layer--)
                      Padding(
                        padding: EdgeInsets.only(
                          left: layer * w * .09,
                          top: layer * 3,
                        ),
                        child: Transform.rotate(
                          angle: layer * .05,
                          child: Jacket(
                            nav.data.catalog.cycles[caption]![layer.clamp(
                              0,
                              nav.data.catalog.cycles[caption]!.length - 1,
                            )],
                            w * .76,
                          ),
                        ),
                      ),
                  ],
                )
              else
                Jacket(i, w),
              if (series) ...[
                gap(12),
                text(caption, d.meta, lines: 2),
                text(
                  '${nav.data.catalog.cycles[caption]!.length} books',
                  d.meta * .9,
                  color: muted,
                ),
              ],
            ],
          ),
          radius: 10,
          first: d.couch && index == 0 && label == 'Books',
        );
      },
      size: width,
      height: series ? width * 1.16 + d.meta * 4.6 + 20 : width / .68,
      more: !series && ids.length > d.columns ? 'See all ${ids.length}' : null,
      open: all,
    );
  }
}

class _AllTitles extends StatefulWidget {
  const _AllTitles(this.d, this.bio, this.label);
  final Display d;
  final Bibliography bio;
  final String label;
  @override
  State<_AllTitles> createState() => _AllTitlesState();
}

class _AllTitlesState extends State<_AllTitles> {
  int sort = 0;
  String search = '';
  @override
  Widget build(BuildContext context) {
    final d = widget.d, b = widget.bio, nav = context.read<AppNavigation>();
    final ids = b.results(widget.label, search, sort);
    final match = search.trim().isEmpty
        ? null
        : b.series
              .where(
                (s) => s.toLowerCase().contains(search.trim().toLowerCase()),
              )
              .singleOrNull;
    return Padding(
      padding: EdgeInsets.fromLTRB(d.gutter, d.top + 8, d.gutter, d.bottom),
      child: Column(
        children: [
          Row(
            children: [
              circle('Back', Icons.chevron_left, nav.back),
              gap(10),
              Expanded(
                child: text(widget.label, d.sectionSize, bold: true, lines: 1),
              ),
              action(
                ['Newest', 'Oldest', 'Title'][sort],
                Icons.sort,
                () => setState(() => sort = (sort + 1) % 3),
                flat: true,
                tv: d.couch,
              ),
            ],
          ),
          TextField(
            autofocus: !d.couch,
            onChanged: (s) => setState(() => search = s),
            decoration: const InputDecoration(
              prefixIcon: WpGlyph(Icons.search),
              hintText: 'Search by title or series',
            ),
          ),
          Wrap(
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              text(
                ids.isEmpty
                    ? 'No titles found'
                    : '${ids.length} ${ids.length == 1 ? "book" : "books"}',
                d.meta,
                color: muted,
              ),
              if (match != null)
                action(
                  '$match · Reading order',
                  null,
                  () => nav.go(
                    Destination.series,
                    id: nav.data.catalog.cycles[match]!.first,
                  ),
                  flat: true,
                  tint: gold,
                ),
            ],
          ),
          Expanded(
            child: CoverGrid(
              d,
              ids.map(nav.data.catalog.book).toList(),
              key: ValueKey((search, sort)),
              onPick: (h) => openHit(context, h),
            ),
          ),
        ],
      ),
    );
  }
}
