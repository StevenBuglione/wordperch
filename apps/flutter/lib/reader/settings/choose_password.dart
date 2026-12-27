import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/access.dart';
import '../../data/admin_door.dart';
import '../../data/biometrics.dart';
import '../../domain/account_rules.dart';
import '../../ui/haptics.dart';
import '../../ui/takes_keyboard.dart';
import '../account_enrollment.dart';
import '../components.dart';
import '../devices/approval_prompt.dart';
import '../devices/words.dart';
import '../front/parts.dart' show largeText;
import '../i18n/language.dart';
import '../password_field.dart';
import '../phone_sign_in.dart';
import '../setup/problem.dart';
import '../setup/recovery_receipt.dart';
import '../setup/step_page.dart';
import 'forgotten_password.dart';
import 'phone_rows.dart';
import 'route.dart';

Future<void> choosePassword(
  BuildContext context,
  Access access,
  String username,
) => Navigator.of(context).push<void>(
  SettingsDetail<void>(
    title: context.words.choosePasswordTitle,
    sheet: false,
    reduced: MediaQuery.disableAnimationsOf(context),
    builder: (_) => ChoosePasswordPage(access, username),
  ),
);

class ChoosePasswordPage extends StatefulWidget {
  const ChoosePasswordPage(this.access, this.username, {super.key});
  final Access access;
  final String username;

  @override
  State<ChoosePasswordPage> createState() => _ChoosePasswordPageState();
}

class _ChoosePasswordPageState extends State<ChoosePasswordPage> {
  late final door = AdminDoor(widget.access.api);
  late final name = TextEditingController(text: widget.username);
  final current = TextEditingController(), password = TextEditingController();
  AdminAccess? standing;
  BiometricKind kind = BiometricKind.none;
  String? recovery;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);
  bool loading = true, busy = false, here = false, proven = false;

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  @override
  void dispose() {
    name.dispose();
    current.dispose();
    password.dispose();
    super.dispose();
  }

  Future<void> load() async {
    AdminAccess? found;
    var biometric = BiometricKind.none;
    try {
      found = await door.access();
      biometric = await door.kind();
    } on Object catch (_) {}
    if (!mounted) return;
    setState(() {
      standing = found;
      kind = biometric;
      here =
          found != null &&
          found.trusted &&
          found.deviceSecret &&
          biometric != BiometricKind.none;
      loading = false;
    });
  }

  Future<void> submit() async {
    final w = context.words;
    if (busy || recovery != null) return;
    if (!longEnoughPassword(password.text)) {
      return setState(() => problemSaid = (w) => w.setupPhonePasswordShort);
    }
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problemSaid = null;
    });
    final withDevice = here;
    NewPassword? result;
    Object? failure;
    try {
      result = withDevice
          ? await door.choosePasswordHere(password.text, w.choosePasswordTitle)
          : await door.changePassword(current.text, password.text);
    } on Object catch (error) {
      failure = error;
    }
    if (!mounted) return;
    final unproven =
        withDevice &&
        const {
          DoorResult.wrongPassword,
          DoorResult.notTrusted,
        }.contains(result?.outcome);
    if (result?.code != null) {
      setState(() => proven = true);
      await WidgetsBinding.instance.endOfFrame;
      if (!mounted) return;
      Haptics.success();
    }
    setState(() {
      busy = false;
      recovery = result?.code;
      if (unproven) here = false;
      problemSaid = (w) => switch (result?.outcome) {
        null => failure == null ? null : setupProblem(w, failure),
        _ when unproven => w.choosePasswordUnproven,
        DoorResult.needsPassword => null,
        final outcome => doorProblem(w, outcome),
      };
    });
  }

  Future<void> forgotten() async {
    final way = await chooseForgottenPassword(
      context,
      admin: standing?.linked ?? false,
    );
    if (way == null || !mounted) return;
    await openEnrollment(context, widget.access, way);
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: !busy && recovery == null,
    onPopInvokedWithResult: (left, _) {
      if (!left && recovery != null) {
        toast(context, context.words.finishAccountSaveFirst);
      }
    },
    child: switch (recovery) {
      final code? => RecoveryReceipt(
        widget.username,
        password.text,
        code,
        saved: () => Navigator.pop(context),
      ),
      null => _form(context),
    },
  );

  Widget _form(BuildContext context) {
    final w = context.words;
    final ready =
        !loading &&
        password.text.isNotEmpty &&
        (here || current.text.isNotEmpty);
    final takesKeyboard = !busy && !largeText(context);
    void typed(String _) => setState(() => problemSaid = null);
    return SetupStepPage(
      title: w.choosePasswordTitle,
      about: w.choosePasswordAbout,
      back: () => Navigator.maybePop(context),
      busy: busy,
      problem: problem,
      primary: here
          ? w.choosePasswordWith(biometricName(w, kind))
          : w.choosePasswordSave,
      onPrimary: ready ? () => unawaited(submit()) : null,
      secondary: loading
          ? null
          : here
          ? w.choosePasswordKnown
          : w.forgottenPassword,
      onSecondary: here
          ? () => setState(() => here = false)
          : () => unawaited(forgotten()),
      children: [
        if (loading)
          const Center(child: CircularProgressIndicator.adaptive())
        else
          LoginFields(
            proven: proven,
            child: PhoneGroup([
              TextField(
                controller: name,
                readOnly: true,
                canRequestFocus: false,
                autofillHints: const [AutofillHints.username],
                decoration: phoneCredential(context, w.settingsUsername),
              ),
              if (!here)
                TakesKeyboard(
                  ready: takesKeyboard,
                  builder: (focus) => PasswordField(
                    current,
                    focus: focus,
                    label: w.currentPassword,
                    known: true,
                    enabled: !busy,
                    onChanged: typed,
                  ),
                ),
              TakesKeyboard(
                key: const ValueKey('new'),
                ready: here && takesKeyboard,
                builder: (focus) => PasswordField(
                  password,
                  focus: focus,
                  label: w.newPassword,
                  enabled: !busy,
                  onChanged: typed,
                  onSubmitted: () => unawaited(submit()),
                ),
              ),
            ], footer: w.setupPhonePasswordRule),
          ),
      ],
    );
  }
}
