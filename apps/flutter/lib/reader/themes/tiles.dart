import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../domain/page_theme.dart';
import '../../kit.dart';
import '../display_options.dart';
import '../i18n/language.dart';
import 'editor.dart';

String themeName(ReaderStrings w, PageTheme theme) => switch (theme) {
  PageTheme.perch => w.readerThemePerch,
  PageTheme.mist => w.readerThemeMist,
  PageTheme.parchment => w.readerThemeParchment,
  PageTheme.moss => w.readerThemeMoss,
  PageTheme.ink => w.readerThemeInk,
  PageTheme.harbor => w.readerThemeHarbor,
};

class ThemeTiles extends StatelessWidget {
  const ThemeTiles(this.edit, {super.key});
  final ThemeEditor edit;

  @override
  Widget build(BuildContext context) {
    final large = MediaQuery.textScalerOf(context).scale(15) > 22;
    final across = large ? 2 : 3;
    final light = PageTone.lit(
      edit.shade,
      MediaQuery.platformBrightnessOf(context),
    );
    const themes = PageTheme.values;
    return Column(
      spacing: 10,
      children: [
        for (var at = 0; at < themes.length; at += across)
          IntrinsicHeight(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 10,
              children: [
                for (final theme in themes.skip(at).take(across))
                  Expanded(child: _Tile(edit, theme, light: light)),
              ],
            ),
          ),
      ],
    );
  }
}

class _Tile extends StatelessWidget {
  const _Tile(this.edit, this.theme, {required this.light});
  final ThemeEditor edit;
  final PageTheme theme;
  final bool light;

  @override
  Widget build(BuildContext context) {
    final w = context.words, tone = Tones.of(context);
    final selected = edit.ownCopy == null && edit.theme == theme;
    final page = PageTone(theme, light: light);
    final sample = page.palette(context);
    final own = edit.look.adjustments(theme);
    final bold = switch (own['bold']) {
      'on' => true,
      'off' => false,
      _ => theme.bold,
    };
    final font = own['font'] ?? theme.font;
    final face = type(
      30,
      book: font != 'inter',
      bold: bold,
      color: sample.ink,
      height: 1.1,
    );
    final uploaded = font.startsWith('font:') && selected;
    return Semantics(
      selected: selected,
      child: Press(
        themeName(w, theme),
        () => edit.chooseTheme(theme),
        AnimatedContainer(
          duration: motion(context, 180),
          curve: curve,
          constraints: const BoxConstraints(minHeight: 82),
          padding: const EdgeInsets.symmetric(vertical: 9, horizontal: 6),
          decoration: BoxDecoration(
            color: sample.background,
            borderRadius: BorderRadius.circular(UiCorner.card),
          ),
          foregroundDecoration: BoxDecoration(
            borderRadius: BorderRadius.circular(UiCorner.card),
            border: Border.all(
              color: selected ? tone.ink : tone.ink.withValues(alpha: .16),
              width: selected ? 2.5 : 1,
            ),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Text(
                w.clientAa,
                textScaler: TextScaler.noScaling,
                style: uploaded
                    ? face.copyWith(fontFamily: edit.r.pageFamily)
                    : face,
              ),
              gap(3),
              FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  themeName(w, theme),
                  textScaler: MediaQuery.textScalerOf(
                    context,
                  ).clamp(maxScaleFactor: 1.8),
                  style: type(
                    13,
                    weight: selected ? FontWeight.w600 : FontWeight.w500,
                    color: sample.ink,
                  ),
                ),
              ),
            ],
          ),
        ),
        radius: UiCorner.card,
        grow: false,
      ),
    );
  }
}

class SavedLooks extends StatelessWidget {
  const SavedLooks(this.edit, this.copies, {super.key});
  final ThemeEditor edit;
  final List<FocusDesign> copies;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    child: Row(
      spacing: 8,
      children: [
        for (final copy in copies)
          PillChoice(
            copy.name!,
            selected: edit.ownCopy == copy,
            choose: () => edit.chooseCopy(copy),
          ),
      ],
    ),
  );
}

class PillChoice extends StatelessWidget {
  const PillChoice(
    this.label, {
    required this.selected,
    required this.choose,
    this.style,
    super.key,
  });
  final String label;
  final bool selected;
  final VoidCallback choose;
  final TextStyle? style;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      selected: selected,
      child: Press(
        label,
        choose,
        AnimatedContainer(
          duration: motion(context, 180),
          constraints: const BoxConstraints(minHeight: 44, minWidth: 64),
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
          decoration: ShapeDecoration(
            color: tone.ink.withValues(alpha: selected ? .18 : .08),
            shape: StadiumBorder(
              side: BorderSide(
                color: selected ? tone.ink : Colors.transparent,
                width: 2,
              ),
            ),
          ),
          child: Center(
            widthFactor: 1,
            child: Text(
              label,
              style: (style ?? type(17)).copyWith(color: tone.ink),
            ),
          ),
        ),
        grow: false,
      ),
    );
  }
}
