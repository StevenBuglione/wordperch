import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import 'appearance_controls.dart';
import 'palette.dart';
import 'profile.dart';

class FocusThemes extends StatelessWidget {
  const FocusThemes(
    this.profile, {
    required this.words,
    required this.chooseWords,
    required this.customize,
    required this.defaultSerif,
    super.key,
  });
  final FocusProfile profile;
  final int words;
  final VoidCallback chooseWords;
  final VoidCallback? customize;
  final bool defaultSerif;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final scale = MediaQuery.textScalerOf(context);
    final large = scale.scale(16) > 21;
    final c = profile.collection;
    final tone = Tones.of(context);
    final items = c.items;
    final presets = FocusPreset.values.length;
    Widget tile(int i) => _ThemeTile(
      items[i],
      i == c.selected,
      defaultSerif,
      () => profile.change((c) => c.select(i)),
    );
    Widget tiles(int start, int end) {
      final count = large ? 2 : 3;
      return Column(
        spacing: 10,
        children: [
          for (int row = start; row < end; row += count)
            IntrinsicHeight(
              child: Row(
                spacing: 10,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (int n = row; n < row + count; n++)
                    Expanded(
                      child: n < end ? tile(n) : const SizedBox.shrink(),
                    ),
                ],
              ),
            ),
        ],
      );
    }

    void size(int step) {
      final design = profile.design;
      profile.update(
        design.set(FocusDial.size, design.value(FocusDial.size) + step),
      );
    }

    Widget capsule(Widget child) => DecoratedBox(
      decoration: BoxDecoration(
        color: tone.ink.withValues(alpha: .145),
        borderRadius: BorderRadius.circular(32),
      ),
      child: child,
    );
    Widget letter(bool larger) => Expanded(
      child: Press(
        larger ? w.rsvpLarger : w.rsvpSmaller,
        () => size(larger ? 5 : -5),
        SizedBox(
          height: 54,
          child: Center(
            child: Text(
              'A',
              textScaler: TextScaler.noScaling,
              style: type(
                larger ? 26 : 18,
                color: tone.ink,
                weight: FontWeight.w500,
              ),
            ),
          ),
        ),
        grow: false,
      ),
    );
    final wordLabel = words == 1 ? w.rsvpSingle : w.rsvpGroup(words);
    final grouping = capsule(
      Press(
        '${w.readerWordsAtOnce}, $words',
        chooseWords,
        Container(
          constraints: const BoxConstraints(minHeight: 54),
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Flexible(
                child: text(wordLabel, 17, bold: true, align: TextAlign.center),
              ),
              gap(8),
              Icon(Icons.unfold_more_rounded, size: 19, color: tone.ink),
            ],
          ),
        ),
        grow: false,
      ),
    );
    final sizing = capsule(
      Row(
        children: [
          letter(false),
          Container(
            width: 1,
            height: 26,
            color: tone.ink.withValues(alpha: .21),
          ),
          letter(true),
        ],
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (large) ...[
          sizing,
          gap(8),
          grouping,
        ] else
          Row(
            spacing: 10,
            children: [
              Expanded(child: sizing),
              Expanded(child: grouping),
            ],
          ),
        gap(4),
        Row(
          children: [
            circle(
              w.rsvpDim,
              Icons.dark_mode_outlined,
              () => profile.brightness(12),
              flat: true,
            ),
            Expanded(
              child: FocusSlider(
                w.rsvpBrightness,
                c.brightness,
                12,
                100,
                profile.brightness,
                inline: true,
              ),
            ),
            circle(
              w.rsvpRestoreBrightness,
              Icons.light_mode_outlined,
              () => profile.brightness(100),
              flat: true,
            ),
          ],
        ),
        gap(12),
        if (items.length > presets) ...[
          Padding(
            padding: const EdgeInsets.fromLTRB(4, 0, 4, 10),
            child: text(w.rsvpMyThemes, 18, bold: true, phone: PhoneText.body),
          ),
          tiles(presets, items.length),
          gap(16),
        ],
        tiles(0, presets),
        if (customize case final open?) ...[
          gap(14),
          capsule(
            Press(
              w.rsvpCustomize,
              open,
              Container(
                constraints: const BoxConstraints(minHeight: 54),
                padding: const EdgeInsets.all(10),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    Icon(Icons.tune_rounded, size: 22, color: tone.ink),
                    gap(10),
                    Flexible(
                      child: text(
                        w.rsvpCustomize,
                        18,
                        bold: true,
                        tracking: -.4,
                        phone: PhoneText.body,
                      ),
                    ),
                  ],
                ),
              ),
              grow: false,
            ),
          ),
        ],
      ],
    );
  }
}

class _ThemeTile extends StatelessWidget {
  const _ThemeTile(this.design, this.selected, this.defaultSerif, this.choose);
  final FocusDesign design;
  final bool selected, defaultSerif;
  final VoidCallback choose;
  @override
  Widget build(BuildContext context) {
    final label = presetLabel(context.words, design);
    final paint = FocusPaint(design);
    final serif = design.family == null
        ? defaultSerif
        : design.family != 'inter';
    final ink = Tones.of(context).ink;
    return Semantics(
      selected: selected,
      child: Press(
        label,
        choose,
        AnimatedContainer(
          duration: motion(context, 155),
          constraints: const BoxConstraints(minHeight: 76),
          padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 9),
          decoration: BoxDecoration(
            color: paint.background,
            borderRadius: BorderRadius.circular(18),
            border: Border.all(
              width: 2.5,
              color: selected
                  ? (paint.light ? phoneTint : ink)
                  : ink.withValues(alpha: .08),
            ),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Text.rich(
                TextSpan(
                  text: 'A',
                  children: [
                    TextSpan(
                      text: 'a',
                      style: TextStyle(
                        color: paint.highlight ? paint.accent : paint.text,
                      ),
                    ),
                  ],
                ),
                style: type(
                  26,
                  book: serif,
                  weight: FontWeight.values[paint.weight - 1],
                  color: paint.text,
                  height: 1.1,
                ),
                textScaler: TextScaler.noScaling,
              ),
              gap(3),
              Text(
                label,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                textAlign: TextAlign.center,
                style: type(14, color: paint.text, tracking: -.22),
              ),
            ],
          ),
        ),
        radius: 18,
        grow: false,
      ),
    );
  }
}
