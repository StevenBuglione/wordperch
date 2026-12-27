import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/whole_label.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'spacing_options.dart';
import 'welcome.dart';

class AccessibilityPage extends StatelessWidget {
  const AccessibilityPage({super.key});
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final look = style.settings;
    final w = context.words;
    final reduced = AccessScope.of(context)?.platformMotion == true;
    void adjust(String key, String value) =>
        style.change((s) => s.set(key, value));
    Widget toggle(
      String key,
      String label,
      String help, {
      bool? enabled,
      ValueChanged<bool>? change,
    }) {
      final value = enabled ?? look.enabled(key);
      void save(bool v) => style.change((s) => s.toggle(key, v));
      return SwitchListTile.adaptive(
        contentPadding: EdgeInsets.zero,
        title: Text(label),
        subtitle: Text(help),
        value: value,
        onChanged: change ?? save,
      );
    }

    Widget group(String title, List<Widget> rows) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.only(top: 26, bottom: 14),
          child: Semantics(
            header: true,
            child: text(title, 24, label: true, phone: PhoneText.heading),
          ),
        ),
        ...rows,
      ],
    );
    Widget pick(
      String label,
      String key,
      Map<String, String> choices,
      String current,
    ) {
      return Column(
        children: [
          text(label, 16, color: muted, phone: PhoneText.second),
          gap(5),
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 8,
            children: [
              for (final entry in choices.entries)
                ChoiceChip(
                  materialTapTargetSize: MaterialTapTargetSize.padded,
                  visualDensity: VisualDensity.standard,
                  label: FitLine(Text(entry.value)),
                  selected: entry.key == current,
                  onSelected: (_) => adjust(key, entry.key),
                ),
            ],
          ),
        ],
      );
    }

    Widget binary(
      String key,
      String title,
      String hint,
      String off,
      String on,
    ) {
      final values = {false: off, true: on};
      void change(bool v) => style.change((s) => s.toggle(key, v));
      return ReadingChoice(title, hint, values, look.enabled(key), change);
    }

    final sample = text(
      w.settingsVoiceSampleText,
      19 * look.scale,
      book: look.serif,
      height: 1.5 * look.spacing,
    );
    final rows = [
      sample,
      group(w.settingsText, [
        pick(w.settingsTextSize, 'textScale', {
          '0.92': w.settingsSizeSmall,
          (1.0).toString(): w.settingsSizeMedium,
          '1.2': w.settingsSizeLarge,
          '1.35': w.settingsSizeLarger,
        }, look.scale.toString()),
        toggle('bold', w.settingsBoldText, w.settingsBoldTextNote),
      ]),
      group(w.settingsReadingText, [
        pick(w.settingsReadingFont, 'font', const {
          'newsreader': 'Newsreader',
          'inter': 'Inter',
        }, look.get('font') ?? 'newsreader'),
        SpacingOptions(look, adjust),
      ]),
      group(w.settingsSeeingMotion, [
        toggle(
          'contrast',
          w.settingsIncreaseContrast,
          w.settingsIncreaseContrastNote,
          enabled: look.appearance == Appearance.contrast,
          change: (v) => style.change(
            (s) =>
                s.chooseAppearance(v ? Appearance.contrast : Appearance.dark),
          ),
        ),
        toggle(
          'solid',
          w.settingsReduceTransparency,
          w.settingsReduceTransparencyNote,
        ),
        binary(
          'ring',
          w.settingsFocusRing,
          w.settingsFocusRingNote,
          w.settingsStandard,
          w.settingsBold,
        ),
        if (reduced)
          ListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(w.settingsReduceMotion),
            subtitle: Text(w.settingsReduceMotionSystem),
            trailing: Text(w.commonOn),
          )
        else
          toggle('motion', w.settingsReduceMotion, w.settingsReduceMotionNote),
      ]),
      group(w.settingsFocusListen, [
        pick(w.settingsWordsAtATime, 'focusWords', const {
          '1': '1',
          '2': '2',
          '3': '3',
        }, look.words.toString()),
        gap(16),
        pick(w.settingsTopSpeed, 'focusTop', {
          for (final speed in ReadingSettings.focusSpeeds)
            '$speed': context.words.tvReaderWpm(speed),
        }, look.top.toString()),
        toggle('follow', w.settingsFollowVoice, w.settingsFollowVoiceNote),
      ]),
      group(w.settingsScreenReader, [
        binary(
          'detail',
          w.settingsDetail,
          w.settingsDetailNote,
          w.settingsBrief,
          w.settingsFull,
        ),
      ]),
    ];
    return PreferencePage(
      w.settingsSectionAccessibility,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 620),
          child: ListView(
            padding: const EdgeInsets.fromLTRB(24, 10, 24, 56),
            children: rows,
          ),
        ),
      ),
    );
  }
}
