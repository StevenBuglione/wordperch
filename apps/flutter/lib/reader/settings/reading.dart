import 'package:material_ui/material_ui.dart';

import '../../data/offline/downloads.dart';
import '../../data/reader_fonts.dart';
import '../../data/reading_settings.dart';
import '../../domain/reading_pace.dart';
import '../../kit.dart';
import '../components.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../download_controls.dart';
import '../focus/appearance.dart';
import '../focus/pace_ruler.dart';
import '../focus/profile.dart';
import '../home_settings.dart';
import '../hyphenation.dart';
import '../i18n/language.dart';
import '../spacing_options.dart';
import '../typefaces.dart';
import 'heading.dart';
import 'options.dart';
import 'phone_rows.dart';
import 'spacing_row.dart';

class ReadingSettingsPage extends StatelessWidget {
  const ReadingSettingsPage({
    this.fonts,
    this.downloads,
    this.focusProfile,
    super.key,
  });
  final FocusProfile? focusProfile;
  final ReaderFonts? fonts;
  final Downloads? downloads;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final style = StyleScope.of(context)!;
    final look = style.settings;
    final sizes = {
      .92: w.settingsSizeSmall,
      1.0: w.settingsSizeMedium,
      1.2: w.settingsSizeLarge,
      1.35: w.settingsSizeLarger,
    };
    final scale =
        sizes.keys
            .where((size) => (size - look.scale).abs() < .01)
            .firstOrNull ??
        1.0;
    void adjust(String k, String v) => style.change((s) => s.set(k, v));
    final progress = look.chrome.enabled('playerProgress', fallback: false);
    void setProgress(bool v) =>
        style.change((s) => s.setChrome(s.chrome.change('playerProgress', v)));
    final rows = <Widget>[
      OptionGroup(title: d.mobile ? w.settingsPreview : null, [
        Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (!d.mobile) ...[
                text(w.settingsPreview, d.couch ? 21 : 12, color: muted),
                gap(5),
              ],
              text(
                w.settingsPreviewText,
                (d.couch ? 27 : 17) * look.scale,
                book: look.serif,
                height: 1.32,
              ),
            ],
          ),
        ),
      ]),
      OptionGroup(title: w.settingsDisplay, note: w.settingsDisplayNote, [
        Option(
          w.settingsAppTheme,
          child: Options(
            {
              Appearance.dark: w.settingsModeDark,
              Appearance.paper: w.settingsModePaper,
              Appearance.contrast: w.settingsHighContrast,
            },
            look.appearance,
            (v) => style.change((s) => s.chooseAppearance(v)),
          ),
        ),
        Option(
          w.settingsTextSize,
          hint: w.settingsTextSizeNote,
          child: Options(
            sizes,
            scale,
            (v) => adjust('textScale', v.toString()),
          ),
        ),
        OptionPicker(
          w.settingsReadingSpeed,
          {for (final n in ReadingPace.choices) n: w.settingsWordsAMinute(n)},
          look.pace.wpm,
          (v) => style.change((s) => s.setPace(v)),
          hint: w.settingsReadingSpeedNote,
        ),
        if (!d.mobile)
          Option(
            w.settingsPlayerProgress,
            hint: d.couch
                ? w.settingsPlayerProgressNoteTv
                : w.settingsPlayerProgressNote,
            trailing: Switch(value: progress, onChanged: setProgress),
          ),
        if (!d.couch)
          Option(
            w.settingsReadingWay,
            hint: w.settingsReadingWayNote,
            child: Options(
              {
                ReadingWay.focus: w.readerChromeModeFocus,
                ReadingWay.listen: w.readerChromeModeListen,
                ReadingWay.page: w.readerChromeModePage,
              },
              look.way,
              (v) => style.change((s) => s.chooseWay(v)),
            ),
          ),
      ]),
      if (d.mobile)
        PhoneGroup([
          PhoneToggle(w.clientPageProgress, progress, setProgress),
          PhoneToggle(
            w.clientFocusProgress,
            look.chrome.enabled('focusProgress'),
            (v) => style.change(
              (s) => s.setChrome(s.chrome.change('focusProgress', v)),
            ),
          ),
        ], footer: w.settingsPlayerProgressNote),
      OptionGroup(title: w.settingsThePage, [
        Option(
          w.settingsPage,
          hint: w.settingsPageNote,
          child: Options(
            {
              for (final t in PageTone.values)
                t.name: t.name[0].toUpperCase() + t.name.substring(1),
            },
            look.get('theme') ?? 'night',
            (v) => adjust('theme', v),
          ),
        ),
        Builder(
          builder: (context) => FutureBuilder(
            future: fonts?.ensure(),
            builder: (context, data) {
              final entries = {
                'newsreader': 'Newsreader',
                'inter': 'Inter',
                if (data.hasData)
                  for (final name in data.data!.families.keys)
                    'font:$name': name,
              };
              return OptionPicker(
                w.settingsTypeface,
                entries,
                look.get('font') ?? 'newsreader',
                (v) => adjust('font', v),
              );
            },
          ),
        ),
        for (final e in spacingChoices(look, w).entries)
          if (d.mobile)
            SpacingRow(look, e.key, e.value, adjust)
          else
            Option(
              e.value.$1,
              child: Options(e.value.$3, e.value.$2, (v) => adjust(e.key, v)),
            ),
        Option(
          w.settingsAlignment,
          child: Options(
            {false: w.settingsAlignLeft, true: w.settingsAlignJustified},
            look.justify,
            (v) => adjust('justify', v ? 'on' : 'off'),
          ),
        ),
        if (androidHyphenation)
          if (d.mobile)
            PhoneToggle(
              w.settingsHyphenation,
              look.hyphens,
              (v) => adjust('hyphens', v ? 'on' : 'off'),
            )
          else
            Option(
              w.settingsHyphenation,
              hint: w.settingsHyphenationNote,
              trailing: Switch(
                value: look.hyphens,
                onChanged: (v) => adjust('hyphens', v ? 'on' : 'off'),
              ),
            ),
      ]),
      if (fonts case final readerFonts?)
        OptionGroup(title: w.settingsFonts, note: w.settingsFontsNote, [
          Option(
            w.settingsYourFonts,
            onTap: () => showPage<void>(
              context,
              Typefaces(readerFonts),
              location: const ReaderLocation(['settings', 'fonts'], 'Fonts'),
            ),
          ),
        ]),
      OptionGroup(title: w.settingsHome, [
        Option(
          w.settingsRowOrder,
          hint: d.couch
              ? w.settingsHomeRowsNoteTv
              : w.settingsHomeRowsNoteDevice,
          onTap: () => showPage<void>(
            context,
            const HomeSettings(),
            location: const ReaderLocation(['settings', 'home'], 'Home'),
          ),
        ),
      ]),
      OptionGroup(
        title: w.settingsFocus,
        note: d.mobile
            ? [w.settingsFocusNote, w.settingsFocusPauseNote].join(' ')
            : w.settingsFocusNote,
        [
          if (d.mobile && focusProfile != null)
            Option(
              w.rsvpAppearance,
              onTap: () => showFocusAppearance(context, focusProfile!, look),
            ),
          if (d.mobile)
            Builder(
              builder: (anchor) => PhoneRow(
                w.settingsPace,
                value: w.settingsWordsAMinute(look.phoneSpeed),
                onTap: () => showPaceRuler(
                  anchor,
                  PaceRuler(
                    look.phoneSpeed,
                    look.phoneTop,
                    (v) => adjust('focusWpm', v.toString()),
                  ),
                  inPlace: false,
                ),
              ),
            )
          else
            OptionPicker(
              w.settingsPace,
              {for (final n in look.speeds) n: w.settingsWordsAMinute(n)},
              look.speed,
              (v) => adjust('focusWpm', v.toString()),
            ),
          Option(
            w.settingsWordsAtATime,
            child: Options(
              const {1: '1', 2: '2', 3: '3'},
              look.words,
              (v) => adjust('focusWords', v.toString()),
            ),
          ),
          if (d.mobile)
            PhoneToggle(
              w.settingsFocusPause,
              look.linger,
              (v) => adjust('focusPause', v ? 'on' : 'off'),
            )
          else
            SwitchListTile(
              title: Text(w.settingsFocusPause),
              subtitle: Text(w.settingsFocusPauseNote),
              value: look.linger,
              onChanged: (v) => adjust('focusPause', v ? 'on' : 'off'),
            ),
        ],
      ),
      if (downloads case final saved?)
        OptionGroup([
          Option(
            w.settingsSavedBooks,
            onTap: () => showPage<void>(context, SavedSettings(saved)),
          ),
        ]),
    ];
    return d.mobile
        ? PhoneSettingsPage(w.settingsSectionReading, rows)
        : PreferencePage(
            w.settingsSectionReading,
            ListView(padding: EdgeInsets.zero, children: rows),
          );
  }
}
