import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'settings/heading.dart';
import 'settings/phone_choice.dart';
import 'settings/phone_rows.dart';
import 'settings/spacing_row.dart';
import 'spacing_options.dart';
import 'welcome.dart';

class AccessibilityPage extends StatelessWidget {
  const AccessibilityPage({super.key});
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final look = style.settings;
    final w = context.words;
    final phone = displayOf(context).mobile;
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
      if (phone) return PhoneToggle(label, value, change ?? save);
      return SwitchListTile.adaptive(
        contentPadding: EdgeInsets.zero,
        title: Text(label),
        subtitle: Text(help),
        value: value,
        onChanged: change ?? save,
      );
    }

    Widget group(String title, List<Widget> rows, {String? note}) => phone
        ? PhoneGroup(rows, title: title, footer: note)
        : Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.only(top: 26, bottom: 14),
                child: Semantics(
                  header: true,
                  child: text(title, 24, book: true),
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
      if (phone) {
        return PhoneChoice(
          label,
          choices,
          current,
          (v) => adjust(key, v),
          preview: key == 'textScale',
          fallback: current.startsWith('font:')
              ? current.substring(5)
              : w.readerCustom,
        );
      }
      return Column(
        children: [
          text(label, 16, color: muted),
          gap(5),
          Wrap(
            alignment: WrapAlignment.center,
            spacing: 8,
            children: [
              for (final entry in choices.entries)
                ChoiceChip(
                  materialTapTargetSize: MaterialTapTargetSize.padded,
                  visualDensity: VisualDensity.standard,
                  label: Text(entry.value),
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
      return phone
          ? PhoneChoice(title, values, look.enabled(key), change, help: hint)
          : ReadingChoice(title, hint, values, look.enabled(key), change);
    }

    final sample = text(
      w.settingsVoiceSampleText,
      19 * look.scale,
      book: look.serif,
      height: 1.5 * look.spacing,
    );
    final rows = [
      if (phone)
        PhoneGroup([
          Padding(padding: const EdgeInsets.all(18), child: sample),
        ], title: w.settingsPreview)
      else
        sample,
      group(w.settingsText, [
        pick(w.settingsTextSize, 'textScale', {
          '0.92': w.settingsSizeSmall,
          (1.0).toString(): w.settingsSizeMedium,
          '1.2': w.settingsSizeLarge,
          '1.35': w.settingsSizeLarger,
        }, look.scale.toString()),
        toggle('bold', w.settingsBoldText, w.settingsBoldTextNote),
      ], note: w.settingsBoldTextNote),
      group(w.settingsReadingText, [
        pick(w.settingsReadingFont, 'font', const {
          'newsreader': 'Newsreader',
          'inter': 'Inter',
        }, look.get('font') ?? 'newsreader'),
        if (phone)
          for (final e in spacingChoices(look, w).entries)
            SpacingRow(look, e.key, e.value, adjust)
        else
          SpacingOptions(look, adjust),
      ]),
      group(
        w.settingsSeeingMotion,
        [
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
            if (phone)
              PhoneRow(w.settingsReduceMotion, value: w.commonOn)
            else
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(w.settingsReduceMotion),
                subtitle: Text(w.settingsReduceMotionSystem),
                trailing: Text(w.commonOn),
              )
          else
            toggle(
              'motion',
              w.settingsReduceMotion,
              w.settingsReduceMotionNote,
            ),
        ],
        note: reduced
            ? w.settingsReduceMotionSystem
            : w.settingsReduceMotionNote,
      ),
      group(w.settingsFocusListen, [
        pick(w.settingsWordsAtATime, 'focusWords', const {
          '1': '1',
          '2': '2',
          '3': '3',
        }, look.words.toString()),
        if (!phone) gap(16),
        pick(w.settingsTopSpeed, 'focusTop', {
          for (final speed
              in phone
                  ? ReadingSettings.phoneLimits
                  : ReadingSettings.focusSpeeds)
            '$speed': '$speed wpm',
        }, (phone ? look.phoneLimit : look.top).toString()),
        toggle('follow', w.settingsFollowVoice, w.settingsFollowVoiceNote),
      ], note: w.settingsFollowVoiceNote),
      group(w.settingsScreenReader, [
        binary(
          'detail',
          w.settingsDetail,
          w.settingsDetailNote,
          w.settingsBrief,
          w.settingsFull,
        ),
      ], note: w.settingsDetailNote),
    ];
    if (phone) return PhoneSettingsPage(w.settingsSectionAccessibility, rows);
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
