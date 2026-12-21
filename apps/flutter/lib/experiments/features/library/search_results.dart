import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../catalog/jacket.dart';
import 'catalog_index.dart';
import 'covers.dart';
import 'search_model.dart';

class SearchResults extends StatelessWidget {
  const SearchResults(this.d, this.type, {super.key, this.table = false});
  final Display d;
  final ValueChanged<String> type;
  final bool table;
  @override
  Widget build(BuildContext context) {
    final model = context.watch<SearchModel>();
    final items = model.hits;
    final empty = model.query.trim().isEmpty;
    final covers =
        !table &&
        !model.seriesOnly &&
        (empty || model.scope == Kind.book && d.split && !d.couch);
    void select(Hit h) {
      model.submit();
      openHit(context, h);
    }

    final key = PageStorageKey((model.query, model.scope, model.order, table));
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (d.couch && empty && !model.seriesOnly) ...[
          gap(18),
          text('Browse', 40, bold: true),
          gap(12),
          Wrap(
            spacing: 12,
            children: [
              for (final name in [
                'Books I started',
                'A lighthouse',
                'After Signal Fire',
              ])
                action(
                  name,
                  Icons.search,
                  () => type(name),
                  size: 64,
                  tv: true,
                ),
            ],
          ),
        ],
        if (model.kinds.length > 1 && !empty)
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: [
                for (final kind in [null, ...model.kinds])
                  action(
                    kind?.scope ?? 'All',
                    null,
                    () => model.filter(kind),
                    tv: d.couch,
                    flat: true,
                    tint: model.scope == kind ? gold : muted,
                  ),
              ],
            ),
          ),
        Expanded(
          child: items.isEmpty
              ? _Recovery(type)
              : covers
              ? CoverGrid(
                  d,
                  items,
                  key: key,
                  onPick: select,
                  search: true,
                  first: false,
                )
              : ListView.separated(
                  key: key,
                  itemCount: items.length,
                  padding: EdgeInsets.symmetric(vertical: d.spacing),
                  separatorBuilder: (_, _) =>
                      Divider(color: glass, height: d.spacing),
                  itemBuilder: (_, i) =>
                      SearchRow(d, items[i], () => select(items[i])),
                ),
        ),
      ],
    );
  }
}

class SearchRow extends StatelessWidget {
  const SearchRow(this.d, this.hit, this.run, {super.key});
  final Display d;
  final Hit hit;
  final VoidCallback run;
  @override
  Widget build(BuildContext context) {
    final size = d.couch ? 74.0 : 48.0;
    return Press(
      hit.title,
      run,
      Padding(
        padding: const EdgeInsets.all(6),
        child: Row(
          children: [
            if (hit.kind == Kind.book ||
                hit.kind == Kind.series ||
                hit.kind == Kind.author)
              Jacket(hit.id, size)
            else if (hit.recorded)
              Album(hit.id, size)
            else
              SizedBox(
                width: size,
                child: WpGlyph(
                  switch (hit.kind) {
                    Kind.person => Icons.person_outline,
                    Kind.passage => Icons.format_quote,
                    _ => Icons.edit_note,
                  },
                  size: size * .75,
                  color: gold,
                ),
              ),
            gap(d.couch ? 24 : 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(hit.title, d.meta * 1.24, lines: 2),
                  gap(4),
                  text(hit.subtitle, d.meta, color: muted, lines: 2),
                ],
              ),
            ),
            const WpGlyph(Icons.chevron_right, color: muted),
          ],
        ),
      ),
      radius: 12,
    );
  }
}

class _Recovery extends StatelessWidget {
  const _Recovery(this.type);
  final ValueChanged<String> type;
  @override
  Widget build(BuildContext context) {
    final model = context.watch<SearchModel>();
    final correction = model.suggestion;
    return ListView(
      children: [
        gap(22),
        text('No results', 26, bold: true),
        gap(8),
        if (correction != null)
          action(
            'Did you mean “$correction”?',
            Icons.search,
            () => type(correction),
            flat: true,
            tint: gold,
          )
        else
          text(
            model.seriesOnly
                ? 'Try a shorter series name.'
                : 'Try a name or a detail you remember.',
            18,
            color: muted,
          ),
        gap(16),
        action(
          model.seriesOnly ? 'Browse series' : 'Browse books',
          Icons.library_books_outlined,
          () => type(''),
          flat: true,
        ),
      ],
    );
  }
}
