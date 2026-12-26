import 'package:material_ui/material_ui.dart';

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
    required this.chapter,
    super.key,
  });
  final List<Json> moments, links;
  final ValueChanged<Json> jump;
  final ValueChanged<String> select;
  final Widget? chart;
  final String Function(Json passage) chapter;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tone = Tones.of(context);
    Widget heading(String title) => Padding(
      padding: const EdgeInsets.only(top: 23, bottom: 6),
      child: Semantics(
        header: true,
        child: text(
          title,
          19,
          bold: true,
          tracking: -.35,
          phone: PhoneText.body,
        ),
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
              final shared = e['together'];
              final detail = shared is int && shared >= 2
                  ? words.readerXrayShared(shared)
                  : null;
              return Press(
                name,
                () => select(name),
                Container(
                  constraints: const BoxConstraints(minHeight: 50),
                  padding: const EdgeInsets.symmetric(vertical: 6),
                  child: Row(
                    children: [
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            text(name, 17, weight: FontWeight.w500),
                            if (detail != null) ...[
                              gap(3),
                              text(detail, 15, color: tone.secondary),
                            ],
                          ],
                        ),
                      ),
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
    final chapter = this.chapter(m);
    final quote = m['quote'] as String;
    final tone = Tones.of(context);
    return Press(
      '$chapter, $quote',
      () => jump(m),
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
                    text(
                      quote,
                      19,
                      book: true,
                      lines: 4,
                      height: 1.32,
                      phone: PhoneText.body,
                    ),
                    gap(5),
                    text(
                      chapter,
                      14,
                      color: tone.secondary,
                      phone: PhoneText.second,
                    ),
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
