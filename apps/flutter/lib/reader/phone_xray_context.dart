import 'package:flutter/material.dart';

import '../data/api.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';

class PhoneXrayContext extends StatelessWidget {
  const PhoneXrayContext({
    required this.moments,
    required this.links,
    required this.jump,
    required this.select,
    required this.chart,
    super.key,
  });
  final List<Json> moments, links;
  final void Function(String href, int start) jump;
  final ValueChanged<String> select;
  final Widget? chart;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tone = Tones.of(context);
    Widget heading(String title) => Padding(
      padding: const EdgeInsets.only(top: 23, bottom: 6),
      child: Semantics(
        header: true,
        child: text(title, 19, bold: true, tracking: -.35),
      ),
    );
    Widget lines(Iterable<Widget> rows) => Column(
      children: [
        for (final (i, row) in rows.indexed) ...[
          if (i > 0) Divider(height: 1, color: tone.ink.withValues(alpha: .12)),
          row,
        ],
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (moments.isNotEmpty) ...[
          heading(
            chart == null ? words.notesOrderByChapter : words.readerXrayMoments,
          ),
          lines(moments.map((m) => passage(context, m))),
        ],
        if (chart != null) ...[heading(words.notesOrderByChapter), chart!],
        if (links.isNotEmpty) ...[
          heading(words.clientConnections),
          lines(
            links.map((e) {
              final name = e['name'] as String;
              return Press(
                name,
                () => select(name),
                Container(
                  constraints: const BoxConstraints(minHeight: 48),
                  child: Row(
                    children: [
                      Expanded(child: text(name, 17)),
                      WpGlyph(
                        Icons.chevron_right,
                        size: 17,
                        color: tone.secondary,
                      ),
                    ],
                  ),
                ),
                grow: false,
              );
            }),
          ),
        ],
      ],
    );
  }

  Widget passage(BuildContext context, Json m) {
    final chapter = context.words.readerXrayChapter(m['chapter']);
    final quote = m['quote'] as String;
    final tone = Tones.of(context);
    return Press(
      '$chapter, $quote',
      () => jump(m['href'] as String, m['start'] as int),
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: Row(
          spacing: 14,
          children: [
            Expanded(
              child: Container(
                padding: const EdgeInsetsDirectional.only(start: 14),
                decoration: BoxDecoration(
                  border: BorderDirectional(
                    start: BorderSide(
                      color: tone.ink.withValues(alpha: .24),
                      width: 3,
                    ),
                  ),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(quote, 19, book: true, lines: 4, height: 1.32),
                    gap(5),
                    text(chapter, 14, color: tone.secondary),
                  ],
                ),
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 17, color: tone.secondary),
          ],
        ),
      ),
      grow: false,
    );
  }
}
