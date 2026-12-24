import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoAlertDialog, CupertinoDialogAction, CupertinoTextField;
import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/hint_ink.dart';
import '../../ui/reader_segments.dart';
import '../i18n/language.dart';
import '../settings/phone_switch.dart';
import 'appearance_colors.dart';
import 'appearance_controls.dart';
import 'palette.dart';
import 'profile.dart';

enum FocusPanel { themes, edit, words, font, weight, accentWeight, color }

class FocusEditor extends StatelessWidget {
  const FocusEditor(
    this.profile,
    this.words,
    this.font, {
    required this.open,
    required this.pick,
    required this.duplicate,
    required this.reset,
    required this.remove,
    super.key,
  });
  final FocusProfile profile;
  final String font;
  final int words;
  final ValueChanged<FocusPanel> open;
  final ValueChanged<FocusInk> pick;
  final VoidCallback duplicate, reset, remove;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final design = profile.design;
    final paint = FocusPaint(design);
    final theme = presetLabel(w, design);
    Widget adjust(FocusDial dial, String title, {String suffix = '%'}) =>
        FocusDialRow(profile, dial, title, suffix: suffix);
    Widget toggle(FocusMark key, String title) => _Toggle(
      title,
      design.enabled(key),
      (v) => profile.update(profile.design.toggle(key, v)),
    );
    final guides =
        design.enabled(FocusMark.top) || design.enabled(FocusMark.bottom);
    final marked = design.enabled(FocusMark.highlight);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (words == 1)
          ReaderSegments<int>(
            values: {0: w.rsvpMinimal, 1: w.rsvpPoint, 2: w.rsvpGuided},
            selected: guides
                ? 2
                : marked
                ? 1
                : 0,
            choose: (mode) => profile.update(
              design
                  .toggle(FocusMark.top, mode == 2)
                  .toggle(FocusMark.bottom, mode == 2)
                  .toggle(FocusMark.fixed, true)
                  .toggle(FocusMark.highlight, mode != 0),
            ),
          ),
        FocusGroup(heading: w.rsvpTypeface, [
          FocusRow(w.readerTypeface, () => open(FocusPanel.font), value: font),
          FocusRow(
            w.rsvpWeight,
            () => open(FocusPanel.weight),
            value: weightLabel(w, paint.weight),
          ),
          adjust(FocusDial.size, w.readerTextSize),
          adjust(FocusDial.tracking, w.rsvpSpacing),
          if (words == 1 && paint.fixed)
            adjust(
              displayOf(context).short
                  ? FocusDial.landscapeAnchor
                  : FocusDial.anchor,
              w.rsvpAnchor,
            ),
          adjust(FocusDial.position, w.rsvpPosition),
        ]),
        if (profile.fontUnavailable)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: text(w.rsvpFallback, 15, color: muted),
          ),
        FocusGroup(heading: w.rsvpCue, [
          if (words != 2)
            toggle(FocusMark.fixed, words == 1 ? w.rsvpPin : w.rsvpPinPhrase),
          if (words == 2)
            Padding(
              padding: const EdgeInsets.all(16),
              child: text(w.rsvpPair, 16, phone: PhoneText.body),
            )
          else ...[
            toggle(
              FocusMark.highlight,
              words == 1 ? w.rsvpEmphasize : w.rsvpEmphasizePhrase,
            ),
            if (marked)
              FocusRow(
                w.rsvpHighlightWeight,
                () => open(FocusPanel.accentWeight),
                value: weightLabel(w, design.value(FocusDial.accentWeight)),
              ),
          ],
        ]),
        FocusGroup(heading: w.rsvpLines, [
          toggle(FocusMark.top, w.rsvpUpper),
          toggle(FocusMark.bottom, w.rsvpLower),
          if (guides) ...[
            adjust(FocusDial.width, w.rsvpWidth),
            adjust(FocusDial.thickness, w.rsvpThickness, suffix: ' pt'),
            adjust(FocusDial.opacity, w.rsvpOpacity),
            adjust(FocusDial.gap, w.rsvpGap, suffix: ' pt'),
          ],
        ]),
        FocusGroup(heading: w.rsvpColors, [
          for (final slot in FocusInk.values)
            if ((slot != FocusInk.accent || marked && words != 2) &&
                (slot != FocusInk.guide || guides))
              FocusRow(
                slotLabel(w, slot),
                () => pick(slot),
                sample: paint.raw(slot),
              ),
        ]),
        FocusGroup(heading: theme, [
          FocusRow(w.rsvpCopy, duplicate),
          if (design.adjusted) FocusRow(w.rsvpReset, reset, danger: true),
          if (design.name != null) FocusRow(w.rsvpDelete, remove, danger: true),
        ]),
        Padding(
          padding: const EdgeInsets.fromLTRB(8, 12, 8, 8),
          child: text(w.rsvpHint, 15, color: muted),
        ),
      ],
    );
  }
}

class FocusNameDialog extends StatefulWidget {
  const FocusNameDialog(this.profile, {super.key});
  final FocusProfile profile;
  @override
  State<FocusNameDialog> createState() => _FocusNameDialogState();
}

class _FocusNameDialogState extends State<FocusNameDialog> {
  String name = '';
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final valid =
        widget.profile.collection.canName(name) &&
        !FocusPreset.values.any(
          (p) =>
              presetLabel(w, FocusDesign(p)).toLowerCase() ==
              name.trim().toLowerCase(),
        );
    void submit() {
      if (valid) Navigator.pop(context, name.trim());
    }

    return CupertinoAlertDialog(
      title: Text(w.rsvpCopy),
      content: Padding(
        padding: const EdgeInsets.only(top: 14),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            CupertinoTextField(
              placeholder: w.rsvpName,
              placeholderStyle: TextStyle(color: hintInk(context)),
              padding: const EdgeInsets.all(12),
              autofocus: true,
              maxLength: 32,
              onChanged: (v) => setState(() => name = v),
              onSubmitted: (_) => submit(),
            ),
            if (!valid && name.trim().isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(w.rsvpDuplicate),
              ),
          ],
        ),
      ),
      actions: [
        CupertinoDialogAction(
          onPressed: () => Navigator.pop(context),
          child: Text(w.commonCancel),
        ),
        CupertinoDialogAction(
          isDefaultAction: true,
          onPressed: valid ? submit : null,
          child: Text(w.commonSave),
        ),
      ],
    );
  }
}

class _Toggle extends StatelessWidget {
  const _Toggle(this.title, this.enabled, this.change);
  final String title;
  final bool enabled;
  final ValueChanged<bool> change;
  @override
  Widget build(BuildContext context) => Semantics(
    label: title,
    toggled: enabled,
    excludeSemantics: true,
    onTap: () => change(!enabled),
    child: InkWell(
      onTap: () => change(!enabled),
      borderRadius: BorderRadius.circular(22),
      child: Container(
        constraints: const BoxConstraints(minHeight: 52),
        padding: const EdgeInsets.fromLTRB(16, 5, 12, 5),
        child: Row(
          children: [
            Expanded(child: text(title, 17, tracking: -.25)),
            gap(8),
            PhoneSwitch(enabled, change),
          ],
        ),
      ),
    ),
  );
}
