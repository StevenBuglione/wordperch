import '../ui/reader_slider.dart';
import 'package:flutter/material.dart';
import '../kit.dart';
import 'reading_session.dart';
import 'components.dart';

enum PageTone {
  night(base, white),
  graphite(Color(0xff1f1f21), Color(0xffd9d6d0)),
  sepia(Color(0xfff2e8d5), Color(0xff4b3a2a)),
  paper(Color(0xfffaf8f4), Color(0xff1e1d1b));

  const PageTone(this.background, this.ink);
  final Color background, ink;
  static PageTone of(ReadingSession r) => r.focus
      ? night
      : values.firstWhere(
          (t) => t.name == r.look.get('theme'),
          orElse: () => night,
        );
}

Color pageColor(ReadingSession r) =>
    r.playing ? Colors.black : PageTone.of(r).background;
Color pageInk(ReadingSession r) => PageTone.of(r).ink;

class DisplayOptions extends StatelessWidget {
  const DisplayOptions(this.r, {super.key});
  final ReadingSession r;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r,
    builder: (c, _) {
      final look = r.look;
      Widget choices(
        String label,
        String key,
        Map<String, String> labels,
        String fallback,
      ) {
        final selected = look.get(key) ?? fallback;
        return Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Column(
            children: [
              text(label, 16, color: muted),
              gap(4),
              Wrap(
                spacing: 6,
                alignment: WrapAlignment.center,
                children: [
                  for (final entry in labels.entries)
                    ChoiceChip(
                      label: Text(entry.value),
                      selected: selected == entry.key,
                      onSelected: (_) => r.adjust(key, entry.key),
                    ),
                ],
              ),
            ],
          ),
        );
      }

      return Column(
        children: [
          if (r.edition.layout == 'pdf')
            ListTile(
              leading: const Icon(Icons.picture_as_pdf_outlined),
              title: const Text('Original pages'),
              trailing: const Icon(Icons.chevron_right),
              onTap: () async {
                try {
                  await r.showPrinted(true);
                  if (c.mounted) Navigator.pop(c);
                } catch (e) {
                  if (c.mounted) toast(c, humanError(e));
                }
              },
            ),
          if (!look.available)
            const Text('Display settings will last until you close this book.'),
          if (r.focus) ...[
            text('${r.wpm} words per minute', 18),
            ReaderSlider(
              min: 150,
              max: look.top.toDouble(),
              divisions: ((look.top - 150) / 25).round(),
              value: r.wpm.toDouble(),
              semanticFormatterCallback: (v) => '${v.round()} words per minute',
              onChanged: (v) => r.pace(v.round()),
            ),
            choices('Words at a time', 'focusWords', const {
              '1': 'One',
              '2': 'Two',
              '3': 'Three',
            }, '1'),
            SwitchListTile(
              title: const Text('Pause at punctuation'),
              value: look.linger,
              onChanged: (b) => r.adjust('focusPause', b ? 'on' : 'off'),
            ),
            choices('Speed limit', 'focusTop', const {
              '250': '250',
              '300': '300',
              '350': '350',
              '400': '400',
              '500': '500',
              '600': '600',
              '900': '900',
            }, '900'),
          ] else ...[
            Wrap(
              spacing: 10,
              alignment: WrapAlignment.center,
              children: [
                for (final theme in PageTone.values)
                  Semantics(
                    selected: PageTone.of(r) == theme,
                    child: IconButton(
                      tooltip:
                          theme.name[0].toUpperCase() + theme.name.substring(1),
                      onPressed: () => r.adjust('theme', theme.name),
                      icon: Container(
                        width: 46,
                        height: 46,
                        decoration: BoxDecoration(
                          color: theme.background,
                          shape: BoxShape.circle,
                          border: Border.all(
                            color: PageTone.of(r) == theme ? gold : glass,
                            width: 2,
                          ),
                        ),
                        child: Center(
                          child: text('Aa', 19, color: theme.ink, book: true),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
            gap(20),
          ],
          text('Text size · ${(look.scale * 100).round()}%', 18),
          ReaderSlider(
            min: .5,
            max: 2,
            divisions: 30,
            value: look.scale,
            semanticFormatterCallback: (v) => '${(v * 100).round()}%',
            onChanged: (v) => r.adjust('textScale', v.toStringAsFixed(2)),
          ),
          choices(
            'Typeface',
            r.focus ? 'focusFont' : 'font',
            const {'newsreader': 'Newsreader', 'inter': 'Inter'}.map(
              (k, v) => MapEntry(r.focus && k == 'newsreader' ? 'serif' : k, v),
            ),
            r.focus ? 'serif' : 'newsreader',
          ),
          if (!r.focus) ...[
            choices('Line spacing', 'spacing', const {
              'compact': 'Compact',
              'normal': 'Normal',
              'relaxed': 'Relaxed',
              'airy': 'Airy',
            }, 'normal'),
            choices('Margins', 'margins', const {
              'narrow': 'Narrow',
              'normal': 'Normal',
              'wide': 'Wide',
            }, 'normal'),
            SwitchListTile(
              title: const Text('Drop caps'),
              value: look.dropCaps,
              onChanged: (v) => r.adjust('dropCaps', v ? 'on' : 'off'),
            ),
            SwitchListTile(
              title: const Text('Justify text'),
              value: look.justify,
              onChanged: (v) => r.adjust('justify', v ? 'on' : 'off'),
            ),
          ],
          if (look.customized) ...[
            const Divider(),
            Wrap(
              alignment: WrapAlignment.center,
              children: [
                TextButton(
                  onPressed: () => r.defaults(promote: true),
                  child: const Text('Make default'),
                ),
                TextButton(
                  onPressed: () => r.defaults(),
                  child: const Text('Use device defaults'),
                ),
              ],
            ),
          ],
        ],
      );
    },
  );
}
