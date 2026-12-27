import 'package:material_ui/material_ui.dart';

import '../../domain/page_theme.dart';
import '../../kit.dart';
import '../../ui/reader_slider.dart';
import '../../ui/reading_tray.dart';
import '../../ui/symbol_view.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'editor.dart';

Color themeFill(BuildContext context) =>
    Tones.of(context).ink.withValues(alpha: .1);

Color themeCard(BuildContext context) => switch (Tones.of(context)) {
  Tones.paper => const Color(0x9effffff),
  Tones.contrast => const Color(0x24ffffff),
  _ => const Color(0x12ffffff),
};

class RoundTool extends StatelessWidget {
  const RoundTool(this.name, this.icon, this.run, {super.key});
  final String name;
  final IconData icon;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Press(
    name,
    run,
    SizedBox.square(
      dimension: 44,
      child: Center(
        child: Container(
          width: 36,
          height: 36,
          alignment: Alignment.center,
          decoration: ShapeDecoration(
            color: themeFill(context),
            shape: const CircleBorder(),
          ),
          child: WpGlyph(icon, size: 19, color: Tones.of(context).ink),
        ),
      ),
    ),
    feel: true,
    grow: false,
  );
}

class SizeButtons extends StatelessWidget {
  const SizeButtons(this.edit, {super.key});
  final ThemeEditor edit;

  @override
  Widget build(BuildContext context) {
    final w = context.words, ink = Tones.of(context).ink;
    final sizes = edit.sizes, now = edit.size;
    final filled = sizes.filled(now);
    Widget half(String name, double? next, double letter) => Expanded(
      child: Semantics(
        enabled: next != null,
        value: w.readerSizeStep(filled, sizes.stops.length),
        child: Press(
          name,
          () => edit.resize(next ?? now),
          SizedBox(
            height: 46,
            child: Center(
              child: Text(
                'A',
                textScaler: TextScaler.noScaling,
                style: type(
                  letter,
                  weight: FontWeight.w500,
                  color: ink.withValues(alpha: next == null ? .35 : 1),
                  height: 1,
                ),
              ),
            ),
          ),
          radius: UiCorner.group,
          grow: false,
        ),
      ),
    );
    return Column(
      children: [
        DecoratedBox(
          decoration: ShapeDecoration(
            color: themeFill(context),
            shape: const StadiumBorder(),
          ),
          child: Row(
            children: [
              half(w.readerSmaller, sizes.smaller(now), 16),
              SizedBox(
                width: 1,
                height: 22,
                child: ColoredBox(color: ink.withValues(alpha: .18)),
              ),
              half(w.readerLarger, sizes.larger(now), 25),
            ],
          ),
        ),
        gap(7),
        ExcludeSemantics(
          child: FractionallySizedBox(
            widthFactor: .56,
            child: Row(
              spacing: 4,
              children: [
                for (var i = 0; i < sizes.stops.length; i++)
                  Expanded(
                    child: AnimatedContainer(
                      duration: motion(context, 180),
                      height: 3,
                      decoration: BoxDecoration(
                        color: ink.withValues(alpha: i < filled ? .85 : .2),
                        borderRadius: BorderRadius.circular(2),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class RoundChoice extends StatelessWidget {
  const RoundChoice(this.name, this.value, this.mark, this.open, {super.key});
  final String name, value;
  final Widget mark;
  final void Function(BuildContext button) open;

  @override
  Widget build(BuildContext context) => Semantics(
    value: value,
    child: Builder(
      builder: (button) => Press(
        name,
        () => open(button),
        Container(
          width: 58,
          height: 46,
          alignment: Alignment.center,
          decoration: ShapeDecoration(
            color: themeFill(context),
            shape: const StadiumBorder(),
          ),
          child: mark,
        ),
        onLongPress: () => open(button),
        radius: UiCorner.group,
        grow: false,
      ),
    ),
  );
}

class ThemeSlider extends StatelessWidget {
  const ThemeSlider({
    required this.label,
    required this.value,
    required this.low,
    required this.high,
    required this.divisions,
    required this.say,
    required this.change,
    this.tells = false,
    super.key,
  });
  final bool tells;
  final String label;
  final double value, low, high;
  final int divisions;
  final String Function(double) say;
  final ValueChanged<double> change;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Semantics(
      label: label,
      child: SliderTheme(
        data: SliderTheme.of(context).copyWith(
          thumbShape: ReadingThumb(
            animate: !MediaQuery.disableAnimationsOf(context),
            fill: Colors.white,
          ),
          overlayShape: SliderComponentShape.noOverlay,
          trackHeight: 5,
          tickMarkShape: SliderTickMarkShape.noTickMark,
          trackShape: const _EdgeTrack(),
          showValueIndicator: tells
              ? ShowValueIndicator.onlyForDiscrete
              : ShowValueIndicator.never,
          valueIndicatorShape: const RoundedRectSliderValueIndicatorShape(),
          valueIndicatorColor: ink,
          valueIndicatorTextStyle: type(
            15,
            weight: FontWeight.w600,
            color: Tones.of(context).canvas,
          ),
        ),
        child: ReaderSlider(
          value: value.clamp(low, high),
          min: low,
          max: high,
          divisions: divisions,
          label: tells ? say(value) : null,
          activeColor: ink.withValues(alpha: .85),
          inactiveColor: ink.withValues(alpha: .2),
          semanticFormatterCallback: say,
          onChanged: (next) {
            if ((next - value).abs() > 1e-6) change(next);
          },
        ),
      ),
    );
  }
}

class _EdgeTrack extends SliderTrackShape with BaseSliderTrackShape {
  const _EdgeTrack();
  static const _thumb = 36.0;

  @override
  Rect getPreferredRect({
    required RenderBox parentBox,
    Offset offset = Offset.zero,
    required SliderThemeData sliderTheme,
    bool isEnabled = false,
    bool isDiscrete = false,
  }) {
    final height = sliderTheme.trackHeight ?? 5;
    return Rect.fromLTWH(
      offset.dx + _thumb / 2,
      offset.dy + (parentBox.size.height - height) / 2,
      parentBox.size.width - _thumb,
      height,
    );
  }

  @override
  void paint(
    PaintingContext context,
    Offset offset, {
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required Animation<double> enableAnimation,
    required TextDirection textDirection,
    required Offset thumbCenter,
    Offset? secondaryOffset,
    bool isDiscrete = false,
    bool isEnabled = false,
  }) {
    final whole = getPreferredRect(
      parentBox: parentBox,
      offset: offset,
      sliderTheme: sliderTheme,
    ).inflateBy(_thumb / 2);
    final round = Radius.circular(whole.height / 2);
    final done = textDirection == TextDirection.ltr
        ? Rect.fromLTRB(whole.left, whole.top, thumbCenter.dx, whole.bottom)
        : Rect.fromLTRB(thumbCenter.dx, whole.top, whole.right, whole.bottom);
    context.canvas
      ..drawRRect(
        RRect.fromRectAndRadius(whole, round),
        Paint()..color = sliderTheme.inactiveTrackColor!,
      )
      ..drawRRect(
        RRect.fromRectAndRadius(done, round),
        Paint()..color = sliderTheme.activeTrackColor!,
      );
  }
}

extension on Rect {
  Rect inflateBy(double sides) =>
      Rect.fromLTRB(left - sides, top, right + sides, bottom);
}

class BrightnessRow extends StatelessWidget {
  const BrightnessRow(this.edit, {this.beside, super.key});
  final ThemeEditor edit;
  final Widget? beside;

  @override
  Widget build(BuildContext context) {
    final soft = Tones.of(context).ink.withValues(alpha: .7);
    return SizedBox(
      height: 44,
      child: Row(
        spacing: 12,
        children: [
          SymbolView(WpSymbol.brightness, size: 20, color: soft),
          Expanded(
            child: ThemeSlider(
              label: context.words.readerBrightness,
              value: edit.brightness.toDouble(),
              low: 12,
              high: 100,
              divisions: 22,
              say: (v) => context.words.readerPercent(v.round()),
              change: (v) => edit.light(v.round()),
            ),
          ),
          SymbolView(WpSymbol.light, size: 26, color: soft),
          ?beside,
        ],
      ),
    );
  }
}

class SpacingRow extends StatelessWidget {
  const SpacingRow({
    required this.label,
    required this.value,
    required this.low,
    required this.high,
    required this.step,
    required this.say,
    required this.change,
    super.key,
  });
  final String label;
  final double value, low, high, step;
  final String Function(double) say;
  final ValueChanged<double> change;

  @override
  Widget build(BuildContext context) {
    final large = MediaQuery.textScalerOf(context).scale(17) > 24;
    final name = text(label, 17, tracking: -.12);
    final slider = ThemeSlider(
      label: label,
      value: value,
      low: low,
      high: high,
      divisions: ((high - low) / step).round(),
      say: say,
      change: change,
      tells: true,
    );
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(20, 1, 18, 1),
      child: large
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                name,
                SizedBox(height: 44, child: slider),
              ],
            )
          : SizedBox(
              height: 44,
              child: Row(
                children: [
                  ConstrainedBox(
                    constraints: const BoxConstraints(minWidth: 96),
                    child: name,
                  ),
                  gap(12),
                  Expanded(child: slider),
                ],
              ),
            ),
    );
  }
}

String shadeName(ReaderStrings w, PageShade shade) => switch (shade) {
  PageShade.light => w.readerShadeLight,
  PageShade.dark => w.readerShadeDark,
  PageShade.match => w.readerShadeMatch,
};
