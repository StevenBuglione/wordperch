import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/clear_top.dart';
import 'i18n/language.dart';
import 'settings/form_sheet.dart';

bool portraitSignIn(BuildContext context) {
  final size = MediaQuery.sizeOf(context);
  return size.width < 600 && size.height >= 540;
}

class PhoneSignIn extends StatelessWidget {
  const PhoneSignIn({required this.heading, required this.fields, super.key});

  final Widget heading, fields;

  static double topInset(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height;
    final scale = MediaQuery.textScalerOf(context).scale(17) / 17;
    return (height * .19 - (scale - 1) * 124).clamp(28.0, 180.0);
  }

  @override
  Widget build(BuildContext context) {
    final edge = MediaQuery.paddingOf(context);
    return ClearTop(
      clock: MediaQuery.paddingOf(context).top,
      child: SingleChildScrollView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        padding: EdgeInsets.fromLTRB(
          UiEdge.page,
          topInset(context) + edge.top,
          UiEdge.page,
          24 + edge.bottom,
        ),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 410),
            child: AutofillGroup(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [heading, gap(24), fields],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

InputDecoration phoneCredential(BuildContext context, String label) {
  final tone = Tones.of(context);
  return InputDecoration(
    labelText: label,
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
