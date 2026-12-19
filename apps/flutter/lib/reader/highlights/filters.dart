import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

import 'package:flutter/material.dart';

import '../../kit.dart';
import '../components.dart';
import 'index.dart';

class HighlightFilters extends StatelessWidget {
  const HighlightFilters(this.index, this.clear, {super.key});
  final HighlightIndex index;
  final VoidCallback clear;

  Future<void> options(
    BuildContext context,
    String title,
    Map<String, String> items,
    String? selected,
    ValueChanged<String?> select,
  ) async {
    final tv = displayOf(context).couch;
    final value = await showPanel<String>(
      context,
      Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(title, tv ? 32 : 22, bold: true),
          gap(14),
          for (final entry in items.entries)
            ListTile(
              autofocus: entry.key == (selected ?? ''),
              title: Text(
                entry.value,
                style: TextStyle(fontSize: tv ? 25 : 16),
              ),
              trailing: entry.key == (selected ?? '')
                  ? const WpGlyph(Icons.check)
                  : null,
              onTap: () => Navigator.pop(context, entry.key),
            ),
        ],
      ),
    );
    if (context.mounted && value != null) {
      select(value.isEmpty ? null : value);
      index.reset();
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    Widget pill(String label, bool chosen, VoidCallback open) => Padding(
      padding: EdgeInsets.only(right: tv ? 14 : 8),
      child: TextButton(
        onPressed: open,
        style: TextButton.styleFrom(
          backgroundColor: chosen ? Colors.white : glass,
          foregroundColor: chosen ? Colors.black : Colors.white,
          padding: EdgeInsets.symmetric(
            horizontal: tv ? 24 : 14,
            vertical: tv ? 17 : 8,
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            ConstrainedBox(
              constraints: BoxConstraints(maxWidth: tv ? 420 : 220),
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(fontSize: tv ? 25 : 15),
              ),
            ),
            const WpGlyph(Icons.expand_more),
          ],
        ),
      ),
    );
    final title =
        index.books.where((v) => v['id'] == index.book).firstOrNull?['title']
            as String?;
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: [
          if (index.books.length > 1 || index.book != null)
            pill(
              title ?? 'All books',
              index.book != null,
              () => options(
                context,
                'Book',
                {
                  '': 'All books',
                  for (final b in index.books)
                    b['id'] as String: '${b['title']}  ·  ${b['count']}',
                },
                index.book,
                (s) => index.book = s,
              ),
            ),
          if (index.tags.isNotEmpty || index.tag != null)
            pill(
              index.tag == null
                  ? context.words.notesHighlightsAllTags
                  : '#${index.tag}',
              index.tag != null,
              () => options(
                context,
                'Tag',
                {'': 'All tags', for (final tag in index.tags) tag: '#$tag'},
                index.tag,
                (s) => index.tag = s,
              ),
            ),
          pill(
            index.period.label,
            index.period != HighlightWhen.any,
            () => options(
              context,
              'When',
              {for (final time in HighlightWhen.values) time.name: time.label},
              index.period.name,
              (s) => index.period = HighlightWhen.values.byName(s!),
            ),
          ),
          if (index.filtered)
            IconButton(
              tooltip: context.words.notesShowAll,
              onPressed: clear,
              icon: const WpGlyph(Icons.close),
            ),
        ],
      ),
    );
  }
}
