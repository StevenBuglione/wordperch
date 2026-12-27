import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../display_options.dart';
import '../focus/palette.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'controls.dart';
import 'editor.dart';
import 'tiles.dart';

Widget _group(BuildContext context, List<Widget> rows, {String? title}) =>
    PhoneGroup(rows, title: title, surface: themeCard(context), after: 18);

class ThemeCustomize extends StatelessWidget {
  const ThemeCustomize(this.edit, {super.key});
  final ThemeEditor edit;

  @override
  Widget build(BuildContext context) {
    final w = context.words, look = edit.look, focus = edit.r.focus;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Fonts(edit),
        gap(14),
        _group(context, [
          PhoneToggle(w.readerBold, edit.bold, (on) => edit.embolden(on: on)),
          if (focus)
            ..._spacing(context)
          else
            PhoneToggle(
              w.readerJustify,
              look.justify,
              (on) => edit.justify(on: on),
            ),
        ]),
        if (focus)
          _FocusGroup(edit)
        else
          _group(context, title: w.readerSpacingTitle, _spacing(context)),
        if (edit.customized)
          _group(context, [
            PhoneRow(
              w.readerThemeReset,
              tint: Tones.of(context).accent,
              disclosure: false,
              onTap: edit.reset,
            ),
          ]),
      ],
    );
  }

  List<Widget> _spacing(BuildContext context) {
    final w = context.words, look = edit.look, focus = edit.r.focus;
    final widest =
        (MediaQuery.sizeOf(context).width * .22 / 4).floorToDouble() * 4;
    String percent(double v) =>
        context.words.readerChapterShare((v * 100).round());
    Widget row(
      String key,
      String label,
      double value, {
      required double low,
      required double high,
      required double step,
      String Function(double)? say,
    }) => SpacingRow(
      label: label,
      value: value,
      low: low,
      high: high,
      step: step,
      say: say ?? percent,
      change: (next) => edit.space(key, next, low: low, high: high),
    );
    final letters = row(
      'letters',
      focus ? w.readerLayoutLetterSpacing : w.readerSpacingLetters,
      look.letters,
      low: 0,
      high: .12,
      step: .01,
    );
    if (focus) return [letters];
    return [
      row(
        'spacing',
        w.readerSpacingLines,
        look.spacing,
        low: .8,
        high: 1.6,
        step: .04,
      ),
      letters,
      row(
        'words',
        w.readerSpacingWords,
        look.wordSpace,
        low: 0,
        high: .5,
        step: .05,
      ),
      row(
        'margins',
        w.readerSpacingMargins,
        look.pageMargin(true),
        low: 8,
        high: widest,
        step: 4,
        say: (v) => percent(v / MediaQuery.sizeOf(context).width),
      ),
    ];
  }
}

class _Fonts extends StatelessWidget {
  const _Fonts(this.edit);
  final ThemeEditor edit;

  @override
  Widget build(BuildContext context) {
    final catalog = edit.r.fonts?.catalog;
    final chosen = catalog?.current(edit.look.font) ?? edit.look.font;
    Widget font(String value, String label, TextStyle style) => PillChoice(
      label,
      selected: chosen == value,
      style: style,
      choose: () => edit.chooseFont(value),
    );
    return Semantics(
      container: true,
      label: context.words.phoneFont,
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        child: Row(
          spacing: 8,
          children: [
            font('newsreader', 'Newsreader', type(20, book: true, height: 1.1)),
            font('inter', 'Inter', type(17).copyWith(fontFamily: 'Inter')),
            for (final family in catalog?.families.keys ?? const <String>[])
              font(
                'font:$family',
                family,
                chosen == 'font:$family'
                    ? type(17).copyWith(fontFamily: edit.r.pageFamily)
                    : type(17),
              ),
          ],
        ),
      ),
    );
  }
}

class _FocusGroup extends StatelessWidget {
  const _FocusGroup(this.edit);
  final ThemeEditor edit;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return _group(context, title: w.settingsFocus, [
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(20, 10, 18, 10),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 6,
          children: [
            text(w.readerGuideColor, 17, tracking: -.12),
            _Swatches(edit),
          ],
        ),
      ),
      PhoneToggle(
        w.readerGuideLines,
        edit.lines,
        (on) => edit.drawLines(on: on),
      ),
      if (!edit.r.playback.sentences)
        PhoneToggle(
          w.readerReadAloud,
          edit.look.focusVoice,
          (on) => edit.speak(on: on),
        ),
      PhoneToggle(
        w.readerPausePunctuation,
        edit.look.linger,
        (on) => edit.linger(on: on),
      ),
    ]);
  }
}

class _Swatches extends StatelessWidget {
  const _Swatches(this.edit);
  final ThemeEditor edit;

  @override
  Widget build(BuildContext context) {
    final w = context.words, ink = Tones.of(context).ink;
    final accent = edit.look.theme
        .colors(light: Tones.of(context) == Tones.paper)
        .accent;
    final paper = PageTone.from(context, edit.look).background;
    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      children: [
        for (final color in GuideColor.values)
          if (color != GuideColor.coral || edit.guide == color)
            Semantics(
              selected: edit.guide == color,
              child: Press(
                switch (color) {
                  GuideColor.none => w.readerGuideNone,
                  GuideColor.theme => w.readerGuideTheme,
                  GuideColor.coral => w.rsvpCoral,
                  GuideColor.amber => w.rsvpAmber,
                  GuideColor.mint => w.rsvpMint,
                  GuideColor.azure => w.rsvpAzure,
                  GuideColor.lilac => w.rsvpLilac,
                },
                () => edit.chooseGuide(color),
                SizedBox.square(
                  dimension: 44,
                  child: Center(
                    child: _dot(
                      color == GuideColor.none
                          ? null
                          : readableInk(
                              Color(0xff000000 | (color.value ?? accent)),
                              paper,
                            ),
                      ink,
                      selected: edit.guide == color,
                    ),
                  ),
                ),
                grow: false,
              ),
            ),
      ],
    );
  }

  Widget _dot(Color? fill, Color ink, {required bool selected}) => Container(
    width: 36,
    height: 36,
    padding: const EdgeInsets.all(4),
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      border: Border.all(color: selected ? ink : Colors.transparent, width: 2),
    ),
    child: DecoratedBox(
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: fill,
        border: fill == null
            ? Border.all(color: ink.withValues(alpha: .5), width: 1.5)
            : null,
      ),
      child: fill == null
          ? Center(
              child: Transform.rotate(
                angle: -.785,
                child: SizedBox(
                  width: 22,
                  height: 1.5,
                  child: ColoredBox(color: ink.withValues(alpha: .5)),
                ),
              ),
            )
          : null,
    ),
  );
}
