import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../domain/page_theme.dart';
import '../../kit.dart';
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

class _Tile extends StatefulWidget {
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

  @override
  State<_Tile> createState() => _TileState();
}

class _TileState extends State<_Tile> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final sample = widget.page.palette(context);
    final still = MediaQuery.disableAnimationsOf(context);
    final contrast = MediaQuery.highContrastOf(context);
    return Semantics(
      button: true,
      selected: widget.chosen,
      label: widget.name,
      excludeSemantics: true,
      onTap: widget.choose,
      child: FocusableActionDetector(
        onShowFocusHighlight: (_) {},
        onFocusChange: (focused) {
          setState(() => _focused = focused);
          if (focused) {
            Scrollable.ensureVisible(
              context,
              alignment: .5,
              duration: motion(context, 160),
            ).ignore();
          }
        },
        actions: {
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              widget.choose();
              return null;
            },
          ),
        },
        child: GestureDetector(
          onTap: widget.choose,
          child: Column(
            children: [
              AnimatedScale(
                scale: _focused && !still ? 1.08 : 1,
                duration: motion(context, 160),
                curve: curve,
                child: Container(
                  height: 124,
                  decoration: BoxDecoration(
                    color: sample.background,
                    borderRadius: BorderRadius.circular(22),
                    border: Border.all(
                      color: _focused && contrast
                          ? Colors.white
                          : sample.ink.withValues(alpha: .2),
                      width: _focused && contrast ? 5 : 1.5,
                    ),
                    boxShadow: [
                      if (_focused) ...const [
                        BoxShadow(
                          color: Color(0x99000000),
                          blurRadius: 30,
                          offset: Offset(0, 16),
                        ),
                        BoxShadow(color: Color(0x38ffffff), blurRadius: 26),
                      ],
                    ],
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
                            book: widget.page.theme.font != 'inter',
                            bold: widget.page.theme.bold,
                            color: sample.ink,
                            height: 1.1,
                          ),
                        ),
                      ),
                      if (widget.chosen)
                        PositionedDirectional(
                          end: 14,
                          top: 12,
                          child: WpGlyph(
                            Icons.check,
                            size: 28,
                            color: sample.ink,
                          ),
                        ),
                    ],
                  ),
                ),
              ),
              gap(_focused ? 16 : 12),
              text(
                widget.name,
                24,
                lines: 1,
                weight: _focused ? FontWeight.w600 : FontWeight.w400,
                color: _focused ? white : muted,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
