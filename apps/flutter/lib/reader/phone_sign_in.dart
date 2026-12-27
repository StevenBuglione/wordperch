import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/whole_label.dart';
import 'i18n/language.dart';
import 'perch/look.dart';
import 'settings/form_sheet.dart';

InputDecoration phoneCredential(BuildContext context, String label) {
  if (PerchLook.on(context)) return perchFace(label, perchQuiet(context));
  final tone = Tones.of(context);
  final (plain, whole) = WholeLabel.of(context, label);
  return InputDecoration(
    labelText: plain,
    label: whole,
    labelStyle: type(17, color: tone.secondary, tracking: -.24),
    floatingLabelStyle: type(17, color: tone.accent),
    filled: false,
    border: InputBorder.none,
    contentPadding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
  );
}

class PhoneSignInButton extends StatelessWidget {
  const PhoneSignInButton({
    required this.busy,
    required this.submit,
    this.label,
    super.key,
  });

  final bool busy;
  final VoidCallback submit;
  final String? label;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final w = context.words;
    final face = DecoratedBox(
      decoration: pane(fill: formAccent(tone)),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 13, horizontal: 16),
        child: Stack(
          alignment: Alignment.center,
          children: [
            Visibility(
              visible: !busy,
              maintainSize: true,
              maintainAnimation: true,
              maintainState: true,
              child: text(
                label ?? w.optionsAccountSignIn,
                19,
                height: 1.2,
                tracking: -.28,
                weight: FontWeight.w600,
                align: TextAlign.center,
                color: formInk(tone),
                phone: PhoneText.body,
              ),
            ),
            if (busy)
              SizedBox.square(
                dimension: 20,
                child: CircularProgressIndicator.adaptive(
                  valueColor: AlwaysStoppedAnimation(formInk(tone)),
                  strokeWidth: 2,
                ),
              ),
          ],
        ),
      ),
    );
    return busy
        ? Semantics(
            liveRegion: true,
            label: w.setupSigninSigningIn,
            excludeSemantics: true,
            child: face,
          )
        : Press(label ?? w.optionsAccountSignIn, submit, face);
  }
}
