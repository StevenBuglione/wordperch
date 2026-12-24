import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../../ui/reader_slider.dart';
import '../../ui/reading_tray.dart';
import '../i18n/language.dart';
import 'profile.dart';

String presetLabel(ReaderStrings w, FocusDesign t) =>
    t.name ??
    switch (t.preset) {
      FocusPreset.pure => w.rsvpPure,
      FocusPreset.night => w.readerThemeNight,
      FocusPreset.graphite => w.readerThemeGraphite,
      FocusPreset.paper => w.readerThemePaper,
      FocusPreset.sepia => w.readerThemeSepia,
      FocusPreset.midnight => w.rsvpMidnight,
    };

String weightLabel(ReaderStrings w, int weight) => [
  w.rsvpLight,
  w.rsvpNormal,
  w.rsvpMedium,
  w.rsvpSemibold,
  w.rsvpBold,
][weight - 3];

class FocusSlider extends StatelessWidget {
  const FocusSlider(
    this.label,
    this.value,
    this.min,
    this.max,
    this.set, {
    this.suffix = '%',
    this.inline = false,
    super.key,
  });
  final String label, suffix;
  final int value, min, max;
  final bool inline;
  final ValueChanged<int> set;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final slider = Semantics(
      label: label,
      child: SliderTheme(
        data: SliderTheme.of(context).copyWith(
          thumbShape: ReadingThumb(
            animate: !MediaQuery.disableAnimationsOf(context),
          ),
          thumbColor: Colors.white,
          trackHeight: 7,
          overlayShape: SliderComponentShape.noOverlay,
        ),
        child: ReaderSlider(
          value: value.toDouble(),
          min: min.toDouble(),
          max: max.toDouble(),
          activeColor: tones.ink,
          inactiveColor: tones.ink.withValues(alpha: .2),
          semanticFormatterCallback: (v) => '${v.round()}$suffix',
          onChanged: (v) {
            if (v.round() != value) set(v.round());
          },
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 19),
        ),
      ),
    );
    if (inline) return slider;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            spacing: 8,
            children: [
              text(label, 16, weight: FontWeight.w500, phone: PhoneText.body),
              text('$value$suffix', 16, color: muted, phone: PhoneText.second),
            ],
          ),
          slider,
        ],
      ),
    );
  }
}

class FocusDialRow extends StatelessWidget {
  const FocusDialRow(
    this.profile,
    this.dial,
    this.label, {
    this.suffix = '%',
    super.key,
  });
  final FocusProfile profile;
  final FocusDial dial;
  final String label, suffix;
  @override
  Widget build(BuildContext context) => FocusSlider(
    label,
    profile.design.value(dial),
    dial.min,
    dial.max,
    (value) => profile.update(profile.design.set(dial, value)),
    suffix: suffix,
  );
}

class FocusGroup extends StatelessWidget {
  const FocusGroup(this.children, {this.heading, super.key});
  final String? heading;
  final List<Widget> children;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (heading != null)
          Padding(
            padding: const EdgeInsets.only(left: 5, top: 18, bottom: 10),
            child: Semantics(
              header: true,
              child: text(
                heading!,
                19,
                bold: true,
                tracking: -.4,
                phone: PhoneText.body,
              ),
            ),
          ),
        DecoratedBox(
          decoration: BoxDecoration(
            color: tone.ink.withValues(alpha: .09),
            borderRadius: BorderRadius.circular(22),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (i, child) in children.indexed) ...[
                if (i > 0)
                  Divider(
                    indent: 16,
                    height: .7,
                    thickness: .7,
                    color: tone.ink.withValues(alpha: .14),
                  ),
                child,
              ],
            ],
          ),
        ),
      ],
    );
  }
}

class FocusRow extends StatelessWidget {
  const FocusRow(
    this.title,
    this.action, {
    this.value,
    this.sample,
    this.checked,
    this.typeface,
    this.danger = false,
    super.key,
  });
  final String title;
  final String? value, typeface;
  final VoidCallback action;
  final Color? sample;
  final bool? checked;
  final bool danger;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      selected: checked,
      child: Press(
        value == null ? title : '$title, $value',
        action,
        Container(
          constraints: const BoxConstraints(minHeight: 52),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
          child: Row(
            children: [
              Expanded(
                child: Wrap(
                  alignment: WrapAlignment.spaceBetween,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  spacing: 8,
                  runSpacing: 4,
                  children: [
                    Text(
                      title,
                      style: type(
                        17,
                        tracking: -.25,
                        color: danger ? const Color(0xffff8984) : tone.ink,
                      ).copyWith(fontFamily: typeface),
                    ),
                    if (value case final detail?)
                      text(detail, 16, color: muted, phone: PhoneText.second),
                  ],
                ),
              ),
              if (sample != null) ...[
                gap(12),
                Container(
                  width: 24,
                  height: 24,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: sample,
                    border: Border.all(color: Colors.white38),
                  ),
                ),
              ],
              if (checked != false && !danger) ...[
                gap(6),
                Icon(
                  checked == true
                      ? Icons.check_rounded
                      : Icons.arrow_forward_ios_rounded,
                  size: checked == true ? 22 : 14,
                  color: checked == true ? tone.accent : tone.secondary,
                ),
              ],
            ],
          ),
        ),
        grow: false,
        radius: 18,
      ),
    );
  }
}
