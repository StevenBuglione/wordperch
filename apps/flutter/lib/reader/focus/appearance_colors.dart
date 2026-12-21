import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import 'appearance_controls.dart';
import 'palette.dart';
import 'profile.dart';

String slotLabel(ReaderStrings w, FocusInk slot) => switch (slot) {
  FocusInk.background => w.rsvpBackground,
  FocusInk.text => w.rsvpInk,
  FocusInk.accent => w.rsvpAccent,
  FocusInk.progress => w.rsvpProgress,
  FocusInk.guide => w.rsvpGuide,
};

class FocusColorPicker extends StatefulWidget {
  const FocusColorPicker(this.profile, this.slot, {super.key});
  final FocusProfile profile;
  final FocusInk slot;
  @override
  State<FocusColorPicker> createState() => _FocusColorPickerState();
}

class _FocusColorPickerState extends State<FocusColorPicker> {
  late HSLColor chosen = HSLColor.fromColor(
    FocusPaint(widget.profile.design).raw(widget.slot),
  );
  void apply(HSLColor next) {
    setState(() => chosen = next);
    final profile = widget.profile;
    profile.update(profile.design.tint(widget.slot, next.toColor().toARGB32()));
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final slot = widget.slot;
    final p = widget.profile;
    final paint = FocusPaint(
      p.design,
      contrast:
          MediaQuery.highContrastOf(context) ||
          Tones.of(context) == Tones.contrast,
    );
    final raw = paint.raw(slot);
    final adjusted = slot == FocusInk.background ? raw : paint.ink(slot);
    final choices = <int, String>{
      0xffffff: w.rsvpSnow,
      0x000000: w.rsvpCoal,
      0xff8677: w.rsvpCoral,
      0xf4be6c: w.rsvpAmber,
      0x65d8b1: w.rsvpMint,
      0x6eb8ff: w.rsvpAzure,
      0xc5a1fe: w.rsvpLilac,
      0xff8eba: w.rsvpRose,
    };
    Widget chip(int value, String label) {
      final selected = p.design.ink(slot) == value;
      final color = Color(0xff000000 | value);
      return Semantics(
        selected: selected,
        child: Press(
          label,
          () => apply(HSLColor.fromColor(color)),
          SizedBox(
            width: 74,
            child: Column(
              children: [
                Container(
                  width: 44,
                  height: 44,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: color,
                    border: Border.all(color: Colors.white38),
                  ),
                  child: selected
                      ? Icon(
                          Icons.check_rounded,
                          color: readableInk(Colors.white, color),
                        )
                      : null,
                ),
                gap(4),
                text(label, 13, align: TextAlign.center),
              ],
            ),
          ),
          grow: false,
        ),
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FocusGroup([
          FocusRow(w.rsvpMatch, () {
            p.update(p.design.tint(slot, null));
            setState(
              () => chosen = HSLColor.fromColor(FocusPaint(p.design).raw(slot)),
            );
          }, checked: p.design.ink(slot) == null),
        ]),
        gap(16),
        LayoutBuilder(
          builder: (context, box) {
            final columns =
                box.maxWidth < 260 ||
                    MediaQuery.textScalerOf(context).scale(13) > 19
                ? 2
                : 4;
            final entries = choices.entries.toList();
            return Column(
              spacing: 12,
              children: [
                for (int i = 0; i < entries.length; i += columns)
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final e in entries.skip(i).take(columns))
                        Expanded(child: chip(e.key, e.value)),
                    ],
                  ),
              ],
            );
          },
        ),
        if (adjusted.toARGB32() != raw.toARGB32())
          Padding(
            padding: const EdgeInsets.only(top: 14),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Icon(Icons.circle, size: 16, color: adjusted),
                gap(6),
                Flexible(child: text(w.rsvpContrast, 15, color: muted)),
              ],
            ),
          ),
        FocusGroup(heading: w.rsvpCustom, [
          FocusSlider(
            w.rsvpHue,
            chosen.hue.round(),
            0,
            360,
            (v) => apply(chosen.withHue(v.toDouble())),
            suffix: '°',
          ),
          FocusSlider(
            w.rsvpSaturation,
            (chosen.saturation * 100).round(),
            0,
            100,
            (v) => apply(chosen.withSaturation(v / 100)),
          ),
          FocusSlider(
            w.rsvpLightness,
            (chosen.lightness * 100).round(),
            0,
            100,
            (v) => apply(chosen.withLightness(v / 100)),
          ),
        ]),
      ],
    );
  }
}
