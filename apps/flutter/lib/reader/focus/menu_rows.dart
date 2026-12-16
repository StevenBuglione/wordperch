import '../i18n/language.dart';
import '../reading_session.dart';

typedef PlayerChoice = ({
  String title,
  String value,
  Map<String, String> options,
  String selected,
});

Map<String, PlayerChoice> menuRows(
  ReadingSession r,
  ReaderStrings w, {
  required bool more,
  required bool page,
}) {
  final look = r.look;
  PlayerChoice row(
    String title,
    String selected,
    Map<String, String> options, {
    String? label,
  }) => (
    title: title,
    value: label ?? options[selected]!,
    options: options,
    selected: selected,
  );
  PlayerChoice toggle(String title, bool enabled) => row(
    title,
    enabled ? 'on' : 'off',
    {'on': w.commonOn, 'off': w.commonOff},
  );
  final themes = {
    'night': w.readerThemeNight,
    'graphite': w.readerThemeGraphite,
    'sepia': w.readerThemeSepia,
    'paper': w.readerThemePaper,
  };
  final theme = look.get('theme');

  final labels = {
    "compact": w.readerLayoutCompact,
    "normal": w.readerLayoutNormal,
    "relaxed": w.readerLayoutRelaxed,
    "airy": w.readerLayoutAiry,
  };
  final family = look.get("font") ?? "newsreader";
  final fonts = r.fonts?.catalog;
  String pct(double v) => w.readerPercent((v * 100).round());
  return page
      ? <String, PlayerChoice>{
          if (!more) ...{
            'theme': row(
              w.readerTheme,
              themes.containsKey(theme) ? theme! : 'night',
              themes,
            ),
            'textScale': row(w.readerTextSize, look.scale.toString(), {
              for (final scale in [0.85, 0.92, 1.0, 1.1, 1.2, 1.35, 1.5])
                scale.toString(): pct(scale),
            }, label: pct(look.scale)),
            'font': row(
              w.readerTypeface,
              fonts?.current(family) ?? family,
              {
                'newsreader': 'Newsreader',
                'inter': 'Inter',
                if (fonts != null)
                  for (final name in fonts.families.keys) 'font:$name': name,
              },
              label: switch (fonts?.current(family) ?? family) {
                'inter' => 'Inter',
                final name when name.startsWith('font:') => name.substring(5),
                _ => 'Newsreader',
              },
            ),
            'spacing': row(
              w.readerPageLayout,
              look.get("spacing") ?? 'normal',
              labels,
              label:
                  labels[look.get("spacing") ?? 'normal'] ??
                  w.readerLayoutNormal,
            ),
          },
        }
      : more
      ? <String, PlayerChoice>{
          'focusWpm': row(w.readerSpeed, '${r.wpm}', {
            for (final speed in look.speeds)
              '$speed': w.readerWordsAMinute(speed, speed),
          }, label: w.readerWpm(r.wpm)),
          if (!r.playback.sentences)
            'focusVoice': toggle(w.readerReadAloud, look.focusVoice),
          'focusPause': toggle(w.readerPausePunctuation, look.linger),
        }
      : <String, PlayerChoice>{
          'focusFont': row(
            w.readerTypeface,
            look.focusSerif ? 'serif' : 'inter',
            {'inter': 'Inter', 'serif': 'Newsreader'},
          ),
          'focusWords': row(w.readerWordsAtOnce, '${look.words}', {
            '1': w.readerOne,
            '2': w.readerTwo,
            '3': w.readerThree,
          }, label: '${look.words}'),
          'theme': row(
            w.readerTheme,
            themes.containsKey(theme) ? theme! : 'night',
            themes,
          ),
        };
}

/// Presets shown in the Page menu are the same keys used by Display Options.
Map<String, (String, String, Map<String, String>)> layoutChoices(
  ReadingSession r,
  ReaderStrings w,
) {
  String stored(String key) => r.look.get(key) ?? 'normal';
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
    'justify': (
      w.readerAlignment,
      r.look.justify ? 'on' : 'off',
      {'off': w.readerAlignLeft, 'on': w.readerJustified},
    ),
    'dropCaps': (
      w.readerFirstLetter,
      r.look.dropCaps ? 'on' : 'off',
      {'on': w.readerFirstLetterLarge, 'off': w.readerFirstLetterPlain},
    ),
  };
}
