import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reader_fonts.dart';
import '../../data/reading_settings.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../account_controls.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../i18n/language_picker.dart';
import '../library_session.dart';
import '../typefaces.dart';
import '../wide/settings_theme.dart';
import 'heading.dart';
import 'item.dart';
import 'pane.dart';
import 'phone_choice.dart';
import 'phone_rows.dart';

class PhoneThemePage extends StatelessWidget implements BroadSettings {
  const PhoneThemePage(this.session, {super.key});
  final LibrarySession session;

  @override
  bool get broad => true;

  Future<void> _restore(BuildContext context, DeviceStyle style) async {
    final w = context.words;
    if (await confirmChange(
      context,
      w.phoneUsualLayoutTitle,
      w.phoneUsualLayoutBody,
      w.phoneUsualLayout,
    )) {
      style.change((s) => s.useUsualLayout());
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final style = StyleScope.of(context);
    if (style == null) return PhoneSettingsPage(w.phoneThemeText, const []);
    final look = style.settings;
    void adjust(String key, String value) =>
        style.change((s) => s.set(key, value));
    final sizes = {
      .92: w.settingsSizeSmall,
      1.0: w.settingsSizeMedium,
      1.2: w.settingsSizeLarge,
      1.35: w.settingsSizeLarger,
    };
    final size = sizes.keys
        .where((size) => (size - look.scale).abs() < .01)
        .firstOrNull;
    Widget kept(PhoneSetting setting, String name, String label) => PhoneToggle(
      label,
      look.enabled(name),
      (on) => style.change((s) => s.toggle(name, on)),
      key: ValueKey(setting),
    );
    final more = [
      PhoneGroup([
        LanguagePicker(
          session.account,
          key: const ValueKey(PhoneSetting.language),
        ),
      ]),
      PhoneGroup(
        [
          kept(
            PhoneSetting.reduceTransparency,
            'solid',
            w.settingsReduceTransparency,
          ),
          if (look.enabled('detail') ||
              MediaQuery.accessibleNavigationOf(context))
            kept(
              PhoneSetting.screenReaderDetail,
              'detail',
              w.phoneReadHighlights,
            ),
          if (look.enabled('bold'))
            kept(PhoneSetting.boldText, 'bold', w.settingsBoldText),
          if (look.enabled('motion'))
            kept(PhoneSetting.reduceMotion, 'motion', w.settingsReduceMotion),
          if (look.enabled('ring'))
            kept(PhoneSetting.focusRing, 'ring', w.settingsFocusRing),
          if (!look.enabled('follow'))
            kept(PhoneSetting.followVoice, 'follow', w.settingsFollowVoice),
        ],
        footer: displayOf(context).roomy
            ? w.widePhoneAccessNote
            : w.phoneAccessNote,
      ),
      if (look.rearranged)
        PhoneGroup([
          SettingsItem(
            w.phoneUsualLayout,
            key: const ValueKey(PhoneSetting.usualLayout),
            action: SettingAction.perform,
            onTap: () => _restore(context, style),
          ),
        ], footer: w.phoneUsualLayoutNote),
    ];
    if (SettingsPane.holds(context)) return WideTheme(session, style, more);
    return PhoneSettingsPage(w.phoneThemeText, [
      PhoneGroup([
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 16, 18, 16),
          child: text(
            w.settingsPreviewText,
            17 * look.scale,
            book: look.serif,
            height: 1.32,
          ),
        ),
      ]),
      PhoneGroup([
        PhoneChoice(
          w.settingsAppTheme,
          {
            Appearance.dark: w.settingsModeDark,
            Appearance.paper: w.settingsModePaper,
            Appearance.contrast: w.settingsHighContrast,
          },
          look.appearance,
          (value) => style.change((s) => s.chooseAppearance(value)),
          key: const ValueKey(PhoneSetting.appTheme),
        ),
        PhoneChoice(
          w.settingsTextSize,
          sizes,
          size,
          (value) => adjust('textScale', value.toString()),
          fallback: w.readerCustom,
          key: const ValueKey(PhoneSetting.textSize),
        ),
        _FontChoice(
          session.fonts,
          look.get('font') ?? 'newsreader',
          (value) => adjust('font', value),
          key: const ValueKey(PhoneSetting.font),
        ),
        PhoneRow(
          w.settingsYourFonts,
          key: const ValueKey(PhoneSetting.ownFonts),
          onTap: () => openPreference<void>(
            context,
            Typefaces(session.fonts),
            location: const ReaderLocation(['settings', 'fonts'], 'Fonts'),
          ),
        ),
      ], footer: w.phoneTextNote),
      ...more,
    ]);
  }
}

class _FontChoice extends StatefulWidget {
  const _FontChoice(this.fonts, this.current, this.choose, {super.key});
  final ReaderFonts fonts;
  final String current;
  final ValueChanged<String> choose;
  @override
  State<_FontChoice> createState() => _FontChoiceState();
}

class _FontChoiceState extends State<_FontChoice> {
  late final own = widget.fonts.ensure();

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: own,
    builder: (context, found) => PhoneChoice(
      context.words.phoneFont,
      {
        'newsreader': 'Newsreader',
        'inter': 'Inter',
        for (final name in found.data?.families.keys ?? const <String>[])
          'font:$name': name,
      },
      widget.current,
      widget.choose,
      fallback: widget.current.startsWith('font:')
          ? widget.current.substring(5)
          : context.words.readerCustom,
    ),
  );
}
