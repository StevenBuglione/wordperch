import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/whole_label.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';

Map<String, (String, String, Map<String, String>)> spacingChoices(
  ReadingSettings look,
  ReaderStrings w,
) {
  String stored(String key) => look.get(key) ?? 'normal';
  return {
    'spacing': (
      w.readerLayoutLineSpacing,
      stored('spacing'),
      {
        'compact': w.readerLayoutCompact,
        'normal': w.readerLayoutNormal,
        'relaxed': w.readerLayoutRelaxed,
        'airy': w.readerLayoutAiry,
      },
    ),
    'paragraphs': (
      w.readerLayoutParagraphSpacing,
      look.get('paragraphs') ?? 'book',
      {
        'book': w.readerLayoutBook,
        'none': w.readerLayoutNone,
        'small': w.readerLayoutSmall,
        'large': w.readerLayoutLarge,
      },
    ),
    'indent': (
      w.readerLayoutIndent,
      look.get('indent') ?? 'book',
      {
        'book': w.readerLayoutBook,
        'small': w.readerLayoutIndentSmall,
        'medium': w.readerLayoutIndentMedium,
        'large': w.readerLayoutIndentLarge,
      },
    ),
    'margins': (
      w.readerLayoutMargins,
      stored('margins'),
      {
        'narrow': w.readerLayoutMarginsNarrow,
        'normal': w.readerLayoutNormal,
        'wide': w.readerLayoutMarginsWide,
      },
    ),
    'letters': (
      w.readerLayoutLetterSpacing,
      stored('letters'),
      {
        'tight': w.readerLayoutTight,
        'normal': w.readerLayoutNormal,
        'loose': w.readerLayoutLoose,
        'looser': w.readerLayoutLooser,
      },
    ),
    'words': (
      w.readerLayoutWordSpacing,
      stored('words'),
      {
        'normal': w.readerLayoutNormal,
        'wide': w.readerLayoutWordsWide,
        'wider': w.readerLayoutWordsWider,
      },
    ),
  };
}

enum Spacing {
  lines('spacing', .8, 1.8, .02),
  paragraphs('paragraphs', 0, 3, .1),
  indent('indent', 0, 4, .25),
  margins('margins', 8, 120, 4),
  letters('letters', -.05, .2, .01),
  words('words', -.1, .6, .05);

  const Spacing(this.key, this.low, this.high, this.step);
  final String key;
  final double low, high, step;
  String choice(String raw, Map<String, String> options) {
    final custom = double.tryParse(raw);
    if (custom != null && custom >= low && custom <= high) return 'custom';
    if (options.containsKey(raw)) return raw;
    return options.containsKey('book') ? 'book' : 'normal';
  }

  String store(double value) =>
      ((value.clamp(low, high) * 1000).round() / 1000).toString();

  double value(ReadingSettings settings) => switch (this) {
    lines => settings.spacing,
    paragraphs => settings.paragraphGap ?? .8,
    indent => settings.indent,
    margins => double.tryParse(settings.get(key) ?? '')?.clamp(low, high) ?? 32,
    letters => settings.letters,
    words => settings.wordSpace,
  };
  String format(ReaderStrings w, double value) {
    final percent = (value * 100).round();
    return switch (this) {
      paragraphs || indent => w.readerLayoutEms(
        w.figures(value.toStringAsFixed(2).replaceFirst(RegExp(r'\.?0+$'), '')),
      ),
      margins => w.readerLayoutPoints(value.round()),
      _ => w.readerPercent(
        '${this != Spacing.lines && percent > 0 ? '+' : ''}$percent',
      ),
    };
  }
}

class SpacingOptions extends StatelessWidget {
  const SpacingOptions(this.settings, this.adjust, {super.key});
  final ReadingSettings settings;
  final void Function(String, String) adjust;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final choices = spacingChoices(settings, w);
    return Column(
      children: [
        for (final kind in Spacing.values) _row(w, kind, choices[kind.key]!),
      ],
    );
  }

  Widget _row(
    ReaderStrings w,
    Spacing kind,
    (String, String, Map<String, String>) choice,
  ) {
    final (label, raw, options) = choice;
    final chosen = kind.choice(raw, options);
    final current = kind.value(settings);

    void set(double value) => adjust(kind.key, kind.store(value));
    return Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Column(
        children: [
          text(label, 16, color: muted, phone: PhoneText.second),
          gap(4),
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 6,
            children: [
              for (final option in {
                ...options,
                'custom': w.readerCustom,
              }.entries)
                ChoiceChip(
                  materialTapTargetSize: MaterialTapTargetSize.padded,
                  visualDensity: VisualDensity.standard,
                  label: FitLine(Text(option.value)),
                  selected: chosen == option.key,
                  onSelected: (_) => option.key == 'custom'
                      ? set(current)
                      : adjust(kind.key, option.key),
                ),
            ],
          ),
          if (chosen == 'custom')
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                IconButton(
                  tooltip: w.readerDecrease(label.toLowerCase()),
                  onPressed: current > kind.low
                      ? () => set(current - kind.step)
                      : null,
                  icon: const WpGlyph(Icons.remove),
                ),
                Semantics(
                  liveRegion: true,
                  child: text(
                    kind.format(w, current),
                    16,
                    phone: PhoneText.body,
                  ),
                ),
                IconButton(
                  tooltip: w.readerIncrease(label.toLowerCase()),
                  onPressed: current < kind.high
                      ? () => set(current + kind.step)
                      : null,
                  icon: const WpGlyph(Icons.add),
                ),
              ],
            ),
        ],
      ),
    );
  }
}
