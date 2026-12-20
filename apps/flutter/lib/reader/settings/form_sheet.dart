import 'package:flutter/cupertino.dart'
    show
        CupertinoDatePicker,
        CupertinoDatePickerMode,
        CupertinoTheme,
        CupertinoThemeData;
import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'heading.dart';
import 'route.dart';

Future<bool?> showPhoneForm(BuildContext context, Widget form) {
  return showModalBottomSheet<bool>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    elevation: 0,
    constraints: const BoxConstraints(),
    backgroundColor: preferenceBackground(context, sheet: true),
    shape: const RoundedRectangleBorder(
      borderRadius: BorderRadius.vertical(top: Radius.circular(32)),
    ),
    clipBehavior: Clip.antiAlias,
    showDragHandle: false,
    sheetAnimationStyle: AnimationStyle(
      duration: motion(context, 385),
      reverseDuration: motion(context, 290),
    ),
    builder: (c) => Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(c).bottom),
      child: SafeArea(top: false, child: form),
    ),
  );
}

class PhoneForm extends StatelessWidget {
  const PhoneForm(
    this.title,
    this.fields, {
    required this.busy,
    required this.submit,
    required this.onSave,
    this.error,
    super.key,
  });
  final String title, submit;
  final List<Widget> fields;
  final bool busy;
  final VoidCallback? onSave;
  final String? error;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return PopScope(
      canPop: !busy,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          gap(9),
          Container(
            width: 46,
            height: 5,
            decoration: BoxDecoration(
              color: tone.ink.withValues(alpha: .28),
              borderRadius: BorderRadius.circular(4),
            ),
          ),
          SettingsHeading(
            title,
            leading: IgnorePointer(
              ignoring: busy,
              child: circle(
                context.words.commonCancel,
                Icons.close_rounded,
                () => Navigator.maybePop(context, false),
              ),
            ),
            actions: [FormAction(submit, busy ? null : onSave)],
          ),
          Flexible(
            child: SingleChildScrollView(
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              padding: EdgeInsets.fromLTRB(
                16,
                displayOf(context).short ? 6 : 20,
                16,
                12,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (error case final message?)
                    Semantics(
                      liveRegion: true,
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(12, 0, 12, 16),
                        child: text(
                          message,
                          18,
                          color: tone == Tones.phoneDark
                              ? const Color(0xffff6961)
                              : tone.ink,
                        ),
                      ),
                    ),
                  ...fields,
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class FormAction extends StatelessWidget {
  const FormAction(
    this.label,
    this.onPressed, {
    this.icon = Icons.check,
    super.key,
  });
  final String label;
  final VoidCallback? onPressed;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final action = onPressed;
    final enabled = action != null;
    final button = AnimatedContainer(
      duration: motion(context, 150),
      width: 44,
      height: 44,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: enabled ? formAccent(tone) : tone.control,
      ),
      child: WpGlyph(
        icon,
        size: 26,
        color: enabled ? formInk(tone) : tone.secondary,
      ),
    );
    return action != null
        ? Press(label, action, button)
        : Semantics(button: true, enabled: false, label: label, child: button);
  }
}

Color formAccent(Tones tone) =>
    tone == Tones.phoneDark ? const Color(0xff0075e6) : tone.accent;
Color formInk(Tones tone) => tone == Tones.paper || tone == Tones.phoneDark
    ? Colors.white
    : Colors.black;

InputDecoration preferenceInput(BuildContext context, String hint) =>
    InputDecoration(
      hintText: hint,
      hintStyle: type(20, color: Tones.of(context).secondary, tracking: -.25),
      filled: false,
      border: InputBorder.none,
      enabledBorder: InputBorder.none,
      focusedBorder: InputBorder.none,
      disabledBorder: InputBorder.none,
      errorBorder: InputBorder.none,
      focusedErrorBorder: InputBorder.none,
      errorMaxLines: 3,
      isDense: true,
      contentPadding: const EdgeInsets.symmetric(vertical: 14),
    );

Future<DateTime?> pickFinishDate(
  BuildContext context,
  DateTime today,
  DateTime? previous,
) async {
  final w = context.words;
  final selected = previous ?? today;
  var draft = DateTime(selected.year, selected.month, selected.day);
  final saved = await showPhoneForm(
    context,
    Builder(
      builder: (c) => PhoneForm(
        previous == null ? w.clientAddFinishDate : w.settingsChangeFinish,
        [
          SizedBox(
            height: 210,
            child: CupertinoTheme(
              data: CupertinoThemeData(
                brightness: Tones.of(c) == Tones.paper
                    ? Brightness.light
                    : Brightness.dark,
              ),
              child: CupertinoDatePicker(
                mode: CupertinoDatePickerMode.date,
                initialDateTime: draft,
                maximumDate: DateTime(today.year, today.month, today.day),
                maximumYear: today.year,
                onDateTimeChanged: (date) => draft = date,
              ),
            ),
          ),
        ],
        busy: false,
        submit: w.commonSave,
        onSave: () => Navigator.pop(c, true),
      ),
    ),
  );
  return saved == true ? draft : null;
}
