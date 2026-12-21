import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../spacing_options.dart';
import 'phone_choice.dart';

class SpacingRow extends StatelessWidget {
  const SpacingRow(
    this.settings,
    this.field,
    this.choice,
    this.adjust, {
    super.key,
  });
  final ReadingSettings settings;
  final String field;
  final (String, String, Map<String, String>) choice;
  final void Function(String, String) adjust;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final kind = Spacing.values.firstWhere((s) => s.key == field);
    final (label, raw, choices) = choice;
    final selected = kind.choice(raw, choices);
    final value = kind.value(settings);
    void set(double v) => adjust(field, kind.store(v));
    return Column(
      children: [
        PhoneChoice(
          label,
          {...choices, 'custom': w.readerCustom},
          selected,
          (v) => v == 'custom' ? set(value) : adjust(field, v),
        ),
        if (selected == 'custom')
          Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                IconButton(
                  tooltip: 'Decrease ${label.toLowerCase()}',
                  onPressed: value > kind.low
                      ? () => set(value - kind.step)
                      : null,
                  icon: const WpGlyph(Icons.remove),
                ),
                Flexible(
                  child: Semantics(
                    liveRegion: true,
                    child: text(kind.format(w, value), 17),
                  ),
                ),
                IconButton(
                  tooltip: 'Increase ${label.toLowerCase()}',
                  onPressed: value < kind.high
                      ? () => set(value + kind.step)
                      : null,
                  icon: const WpGlyph(Icons.add),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
