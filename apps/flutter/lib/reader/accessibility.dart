import 'package:flutter/material.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/options.dart';
import 'spacing_options.dart';
import 'welcome.dart';

class AccessibilityPage extends StatelessWidget {
  const AccessibilityPage({super.key});
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final look = style.settings;
    final reduced = AccessScope.of(context)?.platformMotion == true;
    void adjust(String key, String value) =>
        style.change((s) => s.set(key, value));
    Widget toggle(String key, String label, String help) =>
        SwitchListTile.adaptive(
          contentPadding: EdgeInsets.zero,
          title: Text(label),
          subtitle: Text(help),
          value: look.enabled(key),
          onChanged: (value) => style.change((s) => s.toggle(key, value)),
        );
    Widget heading(String label) => Padding(
      padding: const EdgeInsets.only(top: 26, bottom: 14),
      child: Semantics(header: true, child: text(label, 24, book: true)),
    );
    Widget pick(
      String label,
      String key,
      Map<String, String> choices,
      String current,
    ) => Column(
      children: [
        text(label, 16, color: muted),
        gap(5),
        if (displayOf(context).mobile)
          Options(choices, current, (keyValue) => adjust(key, keyValue))
        else
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 8,
            children: [
              for (final entry in choices.entries)
                ChoiceChip(
                  label: Text(entry.value),
                  selected: entry.key == current,
                  onSelected: (_) => adjust(key, entry.key),
                ),
            ],
          ),
      ],
    );
    return PreferencePage(
      context.words.settingsSectionAccessibility,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 620),
          child: ListView(
            padding: const EdgeInsets.fromLTRB(24, 10, 24, 56),
            children: [
              text(
                context.words.settingsVoiceSampleText,
                19 * look.scale,
                book: look.serif,
                height: 1.5 * look.spacing,
              ),
              heading(context.words.settingsText),
              pick('Text size', 'textScale', {
                for (final size in ReadingChoices.sizes.entries)
                  size.key.toString(): size.value,
              }, look.scale.toString()),
              toggle(
                'bold',
                'Bold text',
                'Every word on screen a step heavier.',
              ),
              heading(context.words.settingsReadingText),
              pick('Reading font', 'font', const {
                'newsreader': 'Newsreader',
                'inter': 'Inter',
              }, look.get('font') ?? 'newsreader'),
              SpacingOptions(look, adjust),
              heading(context.words.settingsSeeingMotion),
              SwitchListTile.adaptive(
                contentPadding: EdgeInsets.zero,
                title: Text(context.words.settingsIncreaseContrast),
                subtitle: Text(context.words.settingsIncreaseContrastNote),
                value: look.appearance == Appearance.contrast,
                onChanged: (v) => style.change(
                  (s) => s.chooseAppearance(
                    v ? Appearance.contrast : Appearance.dark,
                  ),
                ),
              ),
              toggle(
                'solid',
                'Reduce transparency',
                'Bars, menus and the dimming behind sheets are solid.',
              ),
              ReadingChoice(
                context.words.settingsFocusRing,
                context.words.settingsFocusRingNote,
                const {false: 'Standard', true: 'Bold'},
                look.enabled('ring'),
                (v) => style.change((s) => s.toggle('ring', v)),
              ),
              if (reduced)
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(context.words.settingsReduceMotion),
                  subtitle: Text(context.words.settingsReduceMotionSystem),
                  trailing: Text(context.words.commonOn),
                )
              else
                toggle(
                  'motion',
                  'Reduce motion',
                  'Buttons and loading rows stay still.',
                ),
              heading(context.words.settingsFocusListen),
              pick('Words at a time', 'focusWords', const {
                '1': '1',
                '2': '2',
                '3': '3',
              }, look.words.toString()),
              gap(16),
              pick('Top speed', 'focusTop', {
                for (final speed in ReadingSettings.focusSpeeds)
                  '$speed': '$speed wpm',
              }, look.top.toString()),
              toggle(
                'follow',
                'Words follow the voice',
                "When Listen reads, each word is marked as it's said.",
              ),
              heading(context.words.settingsScreenReader),
              ReadingChoice(
                context.words.settingsDetail,
                context.words.settingsDetailNote,
                const {false: 'Brief', true: 'Full'},
                look.enabled('detail'),
                (v) => style.change((s) => s.toggle('detail', v)),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
