import 'package:flutter/material.dart';
import '../data/reading_settings.dart';
import '../kit.dart';

enum Spacing {
  lines(
    'Line spacing',
    'spacing',
    {
      'compact': 'Compact',
      'normal': 'Normal',
      'relaxed': 'Relaxed',
      'airy': 'Airy',
    },
    .8,
    1.8,
    .02,
  ),
  letters(
    'Letter spacing',
    'letters',
    {
      'tight': 'Tight',
      'normal': 'Normal',
      'loose': 'Loose',
      'looser': 'Looser',
    },
    -.05,
    .2,
    .01,
  ),
  words(
    'Word spacing',
    'words',
    {'normal': 'Normal', 'wide': 'Wide', 'wider': 'Wider'},
    -.1,
    .6,
    .05,
  );

  const Spacing(
    this.label,
    this.key,
    this.labels,
    this.low,
    this.high,
    this.step,
  );
  final String label, key;
  final Map<String, String> labels;
  final double low, high, step;
  double value(ReadingSettings settings) => switch (this) {
    lines => settings.spacing,
    letters => settings.letters,
    words => settings.wordSpace,
  };
}

class SpacingOptions extends StatelessWidget {
  const SpacingOptions(this.settings, this.adjust, {super.key});
  final ReadingSettings settings;
  final void Function(String, String) adjust;
  @override
  Widget build(BuildContext context) {
    return Column(children: [for (final kind in Spacing.values) _row(kind)]);
  }

  Widget _row(Spacing kind) {
    final raw = settings.get(kind.key) ?? 'normal';
    final custom = double.tryParse(raw);
    final chosen = custom != null && custom >= kind.low && custom <= kind.high
        ? 'custom'
        : kind.labels.containsKey(raw)
        ? raw
        : 'normal';
    final current = kind.value(settings);
    final percent = (current * 100).round();
    void set(double value) => adjust(
      kind.key,
      ((value.clamp(kind.low, kind.high) * 1000).round() / 1000).toString(),
    );
    return Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Column(
        children: [
          text(kind.label, 16, color: muted),
          gap(4),
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 6,
            children: [
              for (final option in {...kind.labels, 'custom': 'Custom'}.entries)
                ChoiceChip(
                  label: Text(option.value),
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
                  tooltip: 'Decrease ${kind.label.toLowerCase()}',
                  onPressed: current > kind.low
                      ? () => set(current - kind.step)
                      : null,
                  icon: const Icon(Icons.remove),
                ),
                Semantics(
                  liveRegion: true,
                  child: text(
                    '${kind != Spacing.lines && percent > 0 ? '+' : ''}$percent%',
                    16,
                  ),
                ),
                IconButton(
                  tooltip: 'Increase ${kind.label.toLowerCase()}',
                  onPressed: current < kind.high
                      ? () => set(current + kind.step)
                      : null,
                  icon: const Icon(Icons.add),
                ),
              ],
            ),
        ],
      ),
    );
  }
}
