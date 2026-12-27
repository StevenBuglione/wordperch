import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../domain/page_theme.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/reader_slider.dart';
import '../ui/whole_label.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'device_style.dart';
import 'focus/pace_ruler.dart';
import 'hyphenation.dart';
import 'i18n/language.dart';
import 'reading_session.dart';
import 'spacing_options.dart';

@immutable
class PageTone {
  const PageTone(this.theme, {required this.light});
  final PageTheme theme;
  final bool light;

  static const night = PageTone(PageTheme.perch, light: false);
  static const graphite = PageTone(PageTheme.mist, light: false);
  static const sepia = PageTone(PageTheme.parchment, light: true);
  static const paper = PageTone(PageTheme.perch, light: true);
  static const values = [night, graphite, sepia, paper];

  static PageShade shadeOf(BuildContext context, ReadingSettings look) =>
      look.shadeOn(phone: displayOf(context).mobile);

  static bool lit(BuildContext context, PageShade shade) => switch (shade) {
    PageShade.light => true,
    PageShade.dark => false,
    PageShade.match =>
      StyleScope.of(context)?.settings.appearance == Appearance.paper,
  };

  static PageTone from(BuildContext context, ReadingSettings look) =>
      PageTone(look.theme, light: lit(context, shadeOf(context, look)));

  static PageTone of(BuildContext context, ReadingSession r) =>
      r.focus ? night : from(context, r.look);

  String get name => PageTheme.earlierName(theme, light: light) ?? theme.name;
  String said(ReaderStrings w) => switch (name) {
    'night' => w.readerThemeNight,
    'graphite' => w.readerThemeGraphite,
    'sepia' => w.readerThemeSepia,
    _ => w.readerThemePaper,
  };
  Color get background => this == night
      ? base
      : Color(0xff000000 | theme.colors(light: light).paper);
  Color get ink => this == night
      ? white
      : Color(0xff000000 | theme.colors(light: light).ink);

  ({Color background, Color ink}) palette(BuildContext context) {
    if (this == night) {
      final d = displayOf(context);
      if (d.couch || d.readerChrome && !d.short) {
        if (Tones.of(context) == Tones.contrast ||
            MediaQuery.highContrastOf(context)) {
          return (background: Colors.black, ink: Colors.white);
        }
        final page = theme.dark;
        return (
          background: Color(0xff000000 | page.paper),
          ink: Color(0xff000000 | page.ink),
        );
      }
    }
    return (background: background, ink: ink);
  }

  @override
  bool operator ==(Object other) =>
      other is PageTone && other.theme == theme && other.light == light;

  @override
  int get hashCode => Object.hash(theme, light);
}

Color pageInk(BuildContext context, ReadingSession r) =>
    PageTone.of(context, r).ink;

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
        final stored = look.get(key) ?? fallback;
        final selected = key == 'font'
            ? r.fonts?.catalog?.current(stored) ?? stored
            : stored;
        return Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Column(
            children: [
              text(label, 16, color: muted, phone: PhoneText.second),
              gap(4),
              Wrap(
                spacing: 6,
                alignment: WrapAlignment.center,
                children: [
                  for (final entry in labels.entries)
                    ChoiceChip(
                      label: FitLine(Text(entry.value)),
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
          if (r.edition.layout == 'pdf') OriginalPages(r),
          if (!look.available)
            Text(context.words.clientDisplaySettingsWillLastUntilYouClose),
          if (r.focus) ...[
            if (displayOf(context).mobile)
              PaceRuler(
                r.wpm,
                look.phoneTop,
                r.pace,
                key: ValueKey(look.phoneTop),
              )
            else ...[
              text(
                context.words.readerWordsPerMinute(r.wpm),
                18,
                phone: PhoneText.body,
              ),
              if (look.speeds.length > 1)
                ReaderSlider(
                  max: (look.speeds.length - 1).toDouble(),
                  divisions: look.speeds.length - 1,
                  value: look.speedIndex.toDouble(),
                  semanticFormatterCallback: (v) => context.words
                      .readerWordsPerMinute(look.speeds[v.round()]),
                  onChanged: (v) => r.pace(look.speeds[v.round()]),
                ),
            ],
            choices(context.words.settingsWordsAtATime, 'focusWords', {
              '1': context.words.readerOne,
              '2': context.words.readerTwo,
              '3': context.words.readerThree,
            }, '1'),
            SwitchListTile(
              title: Text(context.words.settingsFocusPause),
              value: look.linger,
              onChanged: (b) => r.adjust('focusPause', b ? 'on' : 'off'),
            ),
            choices(context.words.clientSpeedLimit, 'focusTop', {
              for (final speed
                  in displayOf(context).mobile
                      ? ReadingSettings.phoneLimits
                      : ReadingSettings.focusSpeeds)
                '$speed': '$speed',
            }, displayOf(context).mobile ? '1200' : '600'),
          ] else ...[
            Wrap(
              spacing: 10,
              alignment: WrapAlignment.center,
              children: [
                for (final theme in PageTone.values)
                  Semantics(
                    selected: PageTone.of(context, r) == theme,
                    child: IconButton(
                      tooltip: theme.said(context.words),
                      onPressed: () => r.adjust('theme', theme.name),
                      icon: Container(
                        width: 46,
                        height: 46,
                        decoration: BoxDecoration(
                          color: theme.background,
                          shape: BoxShape.circle,
                          border: Border.all(
                            color: PageTone.of(context, r) == theme
                                ? gold
                                : glass,
                            width: 2,
                          ),
                        ),
                        child: Center(
                          child: text(
                            context.words.clientAa,
                            19,
                            color: theme.ink,
                            book: true,
                            phone: PhoneText.body,
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
            gap(20),
          ],
          text(
            context.words.readerTextSizeNow((look.scale * 100).round()),
            18,
            phone: PhoneText.body,
          ),
          ReaderSlider(
            min: .5,
            max: 2,
            divisions: 30,
            value: look.scale,
            semanticFormatterCallback: (v) =>
                context.words.readerChapterShare((v * 100).round()),
            onChanged: (v) => r.adjust('textScale', v.toStringAsFixed(2)),
          ),
          if (r.focus)
            choices(context.words.settingsTypeface, 'focusFont', const {
              'serif': 'Newsreader',
              'inter': 'Inter',
            }, focusTypeface(context, look))
          else
            FutureBuilder(
              future: r.fonts?.ensure(),
              builder: (ctx, data) =>
                  choices(context.words.settingsTypeface, 'font', {
                    'newsreader': 'Newsreader',
                    'inter': 'Inter',
                    if (data.hasData)
                      for (final name in data.data!.families.keys)
                        'font:$name': name,
                  }, 'newsreader'),
            ),
          if (!r.focus) ...[
            if (!displayOf(context).couch) ...[
              choices(context.words.readerPageLayout, 'layout', {
                'scroll': context.words.readerScroll,
                'pages': context.words.readerPages,
              }, 'scroll'),
              if (look.paged && !displayOf(context).mobile)
                choices(context.words.readerPages, 'columns', {
                  '1': context.words.readerOne,
                  '2': context.words.readerTwoSideBySide,
                }, '2'),
            ],
            SpacingOptions(look, r.adjust),
            if (androidHyphenation)
              SwitchListTile(
                title: Text(context.words.readerHyphenation),
                value: look.hyphens,
                onChanged: (v) => r.adjust('hyphens', v ? 'on' : 'off'),
              ),
            SwitchListTile(
              title: Text(context.words.clientDropCaps),
              value: look.dropCaps,
              onChanged: (v) => r.adjust('dropCaps', v ? 'on' : 'off'),
            ),
            SwitchListTile(
              title: Text(context.words.clientJustifyText),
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
                  child: Text(context.words.clientMakeDefault),
                ),
                TextButton(
                  onPressed: r.defaults,
                  child: Text(context.words.clientUseDeviceDefaults),
                ),
              ],
            ),
          ],
        ],
      );
    },
  );
}

class OriginalPages extends StatelessWidget {
  const OriginalPages(this.r, {super.key});
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => ListTile(
    leading: const WpGlyph(Icons.picture_as_pdf_outlined),
    title: Text(context.words.clientOriginalPages),
    trailing: const WpGlyph(Icons.chevron_right),
    onTap: () async {
      try {
        await r.showPrinted(true);
        if (context.mounted) leavePage(context);
      } on Object catch (e) {
        if (context.mounted) toast(context, humanError(e));
      }
    },
  );
}
