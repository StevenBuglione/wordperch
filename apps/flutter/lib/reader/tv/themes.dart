import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../domain/page_theme.dart';
import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../../ui/wp_glyph.dart';
import '../display_options.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import '../themes/controls.dart' show shadeName;
import '../themes/editor.dart';
import '../themes/tiles.dart' show themeName;
import '../tv_controls.dart';
import 'pages.dart';
import 'panel.dart';
import 'voice.dart';

Future<void> showTvThemes(
  BuildContext context,
  LibrarySession session,
  TvControls tv,
  String title,
) {
  if (tv.way == ReadingWay.listen) return showTvVoice(context, tv, title);
  return showTvPanel<void>(
    context,
    (_) => TvThemes(ThemeEditor(tv.r, session.focusProfile), tv),
    dims: false,
  );
}

class TvThemes extends StatefulWidget {
  const TvThemes(this.edit, this.tv, {super.key});
  final ThemeEditor edit;
  final TvControls tv;

  @override
  State<TvThemes> createState() => _TvThemesState();
}

class _TvThemesState extends State<TvThemes> {
  ThemeEditor get edit => widget.edit;
  ReadingSession get r => edit.r;

  @override
  void initState() {
    super.initState();
    unawaited(_fonts());
  }

  Future<void> _fonts() async {
    try {
      await r.fonts?.ensure();
    } on Object {
      return;
    }
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([widget.tv, edit.focus]),
    builder: (context, _) {
      final w = context.words;
      return TvPanel(
        w.readerThemesSettings,
        SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 36),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _size(w),
              if (r.focus && !r.playback.voiced) tvSpeed(w, widget.tv),
              _tiles(context, w),
              _shade(context, w),
              _font(w),
              if (!r.focus) ...[
                if (TvPages.fits(context, r)) _pages(w),
                _justify(w),
              ],
            ],
          ),
        ),
      );
    },
  );

  Widget _size(ReaderStrings w) {
    final sizes = edit.sizes, now = edit.size;
    final smaller = sizes.smaller(now), larger = sizes.larger(now);
    return TvLine(
      w.tvReaderTextSize,
      first: true,
      value: '${(now * 100).round()}%',
      less: () => edit.resize(smaller ?? now),
      more: () => edit.resize(larger ?? now),
      ends: (smaller == null, larger == null),
      run: null,
    );
  }

  Widget _tiles(BuildContext context, ReaderStrings w) {
    final light = PageTone.lit(context, edit.shadeOf(context));
    const themes = PageTheme.values, across = 3;
    return Padding(
      padding: const EdgeInsets.fromLTRB(36, 18, 36, 18),
      child: Column(
        spacing: 24,
        children: [
          for (var at = 0; at < themes.length; at += across)
            Row(
              spacing: 24,
              children: [
                for (final theme in themes.skip(at).take(across))
                  Expanded(
                    child: _Tile(
                      themeName(w, theme),
                      PageTone(theme, light: light),
                      chosen: edit.ownCopy == null && edit.theme == theme,
                      choose: () => edit.chooseTheme(theme),
                    ),
                  ),
              ],
            ),
        ],
      ),
    );
  }

  Widget _shade(BuildContext context, ReaderStrings w) {
    const all = PageShade.values;
    final now = edit.shadeOf(context);
    void to(int by) => edit.chooseShade(all[(now.index + by) % all.length]);
    return TvLine(
      w.readerShade,
      value: shadeName(w, now),
      less: () => to(-1),
      more: () => to(1),
      run: null,
    );
  }

  Widget _font(ReaderStrings w) {
    final catalog = r.fonts?.catalog;
    final all = [
      'newsreader',
      'inter',
      for (final family in catalog?.families.keys ?? const <String>[])
        'font:$family',
    ];
    final now = catalog?.current(edit.look.font) ?? edit.look.font;
    final at = all.indexOf(now);
    void to(int by) => edit.chooseFont(all[(at + by) % all.length]);
    return TvLine(
      w.tvReaderFont,
      value: switch (now) {
        'newsreader' => 'Newsreader',
        'inter' => 'Inter',
        _ => now.replaceFirst('font:', ''),
      },
      less: () => to(-1),
      more: () => to(1),
      run: null,
    );
  }

  Widget _pages(ReaderStrings w) {
    final two = edit.look.columns == 2;
    void turn() => r.adjust('columns', two ? '1' : '2');
    return TvLine(
      w.tvReaderPages,
      value: two ? w.tvReaderTwoPages : w.tvReaderOnePage,
      less: turn,
      more: turn,
      run: null,
    );
  }

  Widget _justify(ReaderStrings w) {
    final on = edit.look.justify;
    void turn() => edit.justify(on: !on);
    return TvLine(
      w.readerJustify,
      value: on ? w.commonOn : w.commonOff,
      less: turn,
      more: turn,
      run: null,
    );
  }
}

class _Tile extends StatelessWidget {
  const _Tile(
    this.name,
    this.page, {
    required this.chosen,
    required this.choose,
  });
  final String name;
  final PageTone page;
  final bool chosen;
  final VoidCallback choose;

  static const _corner = 22.0;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: chosen ? true : null,
    child: Press(
      name,
      choose,
      Builder(
        builder: (context) {
          final focused = Standing.of(context), tones = Tones.of(context);
          return Column(
            children: [
              Lifted(radius: _corner, child: _sample(context)),
              gap(16),
              text(
                name,
                24,
                lines: 1,
                weight: focused ? FontWeight.w600 : FontWeight.w400,
                color: focused ? tones.ink : tones.secondary,
              ),
            ],
          );
        },
      ),
      look: FocusLook.own,
      radius: _corner,
    ),
  );

  Widget _sample(BuildContext context) {
    final sample = page.palette(context);
    return Container(
      height: 124,
      decoration: BoxDecoration(
        color: sample.background,
        borderRadius: BorderRadius.circular(_corner),
        border: Border.all(color: sample.ink.withValues(alpha: .2), width: 1.5),
      ),
      child: Stack(
        fit: StackFit.expand,
        children: [
          Center(
            child: Text(
              context.words.clientAa,
              textScaler: TextScaler.noScaling,
              style: type(
                46,
                book: page.theme.font != 'inter',
                bold: page.theme.bold,
                color: sample.ink,
                height: 1.1,
              ),
            ),
          ),
          if (chosen)
            PositionedDirectional(
              end: 14,
              top: 12,
              child: WpGlyph(Icons.check, size: 28, color: sample.ink),
            ),
        ],
      ),
    );
  }
}
