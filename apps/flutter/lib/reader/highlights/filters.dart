import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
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
    ValueChanged<String?> select, {
    Map<String, String> counts = const {},
  }) async {
    final tv = displayOf(context).couch;
    final value = displayOf(context).readerChrome && items.length <= 10
        ? await showGlassMenu<String>(
            context,
            dismiss: context.words.commonClose,
            origin: AlignmentDirectional.topCenter,
            heading: title,
            items: [
              for (final entry in items.entries)
                GlassMenuItem(
                  entry.key,
                  entry.value,
                  null,
                  checked: entry.key == (selected ?? ''),
                  detail: counts[entry.key],
                ),
            ],
          )
        : await showPanel<String>(
            context,
            Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                text(title, tv ? 32 : 22, bold: true, phone: PhoneText.lead),
                gap(14),
                for (final entry in items.entries)
                  ListTile(
                    autofocus: entry.key == (selected ?? ''),
                    title: Text(
                      [entry.value, ?counts[entry.key]].join('  ·  '),
                      style: TextStyle(
                        fontSize: tv ? 25 : onPhone(context, 17, 16),
                      ),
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
    Widget pill(String label, bool chosen, ValueChanged<BuildContext> open) =>
        Padding(
          padding: EdgeInsets.only(right: tv ? 14 : 8),
          child: Builder(
            builder: (anchor) {
              final tone = Tones.of(anchor);
              final content = Container(
                padding: EdgeInsets.symmetric(
                  horizontal: tv ? 24 : 14,
                  vertical: tv ? 17 : 8,
                ),
                constraints: BoxConstraints(minHeight: tv ? 64 : 44),
                decoration: chosen ? pane(fill: tone.ink) : null,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 5,
                  children: [
                    ConstrainedBox(
                      constraints: BoxConstraints(
                        maxWidth: tv
                            ? 420
                            : math.min(
                                MediaQuery.textScalerOf(anchor).scale(198),
                                math.max(
                                  198,
                                  MediaQuery.sizeOf(anchor).width - 90,
                                ),
                              ),
                      ),
                      child: text(
                        label,
                        tv ? 25 : 15,
                        color: chosen ? tone.canvas : tone.ink,
                        lines: stacksRows(anchor) ? 2 : 1,
                      ),
                    ),
                    WpGlyph(
                      Icons.expand_more,
                      size: tv ? 26 : 16,
                      color: chosen ? tone.canvas : tone.secondary,
                    ),
                  ],
                ),
              );
              return Semantics(
                selected: chosen,
                child: Press(
                  label,
                  () => open(anchor),
                  chosen ? content : GlassSurface(child: content),
                  menu: true,
                ),
              );
            },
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
              title ?? context.words.notesAllBooks,
              index.book != null,
              (anchor) => options(
                anchor,
                context.words.notesHighlightsBook,
                {
                  '': context.words.notesAllBooks,
                  for (final b in index.books)
                    b['id'] as String: b['title'] as String,
                },
                index.book,
                (s) => index.book = s,
                counts: {
                  for (final b in index.books)
                    b['id'] as String: '${b['count']}',
                },
              ),
            ),
          if (index.tags.isNotEmpty || index.tag != null)
            pill(
              index.tag == null
                  ? context.words.notesHighlightsAllTags
                  : '#${index.tag}',
              index.tag != null,
              (anchor) => options(
                anchor,
                context.words.notesHighlightsTag,
                {
                  '': context.words.notesHighlightsAllTags,
                  for (final tag in index.tags) tag: '#$tag',
                },
                index.tag,
                (s) => index.tag = s,
              ),
            ),
          pill(
            _since(context, index.period),
            index.period != HighlightWhen.any,
            (anchor) => options(
              anchor,
              context.words.notesHighlightsWhen,
              {
                for (final time in HighlightWhen.values)
                  time.name: _since(context, time),
              },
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

String _since(BuildContext context, HighlightWhen time) => switch (time) {
  HighlightWhen.any => context.words.notesHighlightsAnyTime,
  HighlightWhen.week => context.words.notesHighlightsPastWeek,
  HighlightWhen.month => context.words.notesHighlightsPastMonth,
  HighlightWhen.year => context.words.notesHighlightsPastYear,
};
