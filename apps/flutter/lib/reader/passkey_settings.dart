import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/takes_keyboard.dart';
import 'components.dart';
import 'phone_sign_in.dart';
import 'settings/phone_rows.dart';

class PasskeySettings extends StatefulWidget {
  const PasskeySettings(this.api, {super.key});
  final Api api;

  static Future<void> open(BuildContext context, Api api) =>
      showPanel<void>(context, PasskeySettings(api));

  @override
  State<PasskeySettings> createState() => _PasskeySettingsState();
}

class _PasskeySettingsState extends State<PasskeySettings> {
  final password = TextEditingController();
  String? notice;
  bool busy = false;
  bool remove = false;

  @override
  void dispose() {
    password.clear();
    password.dispose();
    super.dispose();
  }

  Future<void> submit() async {
    if (busy) return;
    final value = password.text;
    if (value.isEmpty) {
      setState(() => notice = 'Enter your current WordPerch password.');
      return;
    }
    FocusScope.of(context).unfocus();
    password.clear();
    setState(() {
      busy = true;
      notice = null;
    });
    try {
      final accounts = WordPerchAccounts(widget.api);
      await holdPage(
        context,
        () =>
            remove ? accounts.clearPasskeys(value) : accounts.addPasskey(value),
      );
      if (mounted) {
        leavePage(context);
        toast(context, remove ? 'Passkeys removed' : 'Passkey added');
      }
    } on Object catch (error) {
      if (mounted) {
        setState(
          () => notice = error is ApiFailure && error.status == 429
              ? 'Wait a minute and try again.'
              : 'Couldn’t finish. Check your password and try again.',
        );
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      text(
        remove ? 'Remove all passkeys?' : 'Add a passkey',
        24,
        bold: true,
        phone: PhoneText.heading,
        heading: true,
      ),
      gap(12),
      Text(
        remove
            ? 'Your passkeys will no longer sign in to this account. You can still use your WordPerch password.'
            : 'Use your device’s screen lock to sign in. Confirm your WordPerch password to continue.',
      ),
      gap(18),
      PhoneGroup([
        TakesKeyboard(
          ready: !busy,
          builder: (focus) => TextField(
            focusNode: focus,
            controller: password,
            enabled: !busy,
            obscureText: true,
            autocorrect: false,
            enableSuggestions: false,
            autofillHints: const [AutofillHints.password],
            decoration: phoneCredential(context, 'WordPerch password'),
            textInputAction: TextInputAction.go,
            onSubmitted: (_) => submit(),
          ),
        ),
      ]),
      if (notice case final message?)
        Semantics(liveRegion: true, child: Text(message)),
      gap(14),
      PhoneSignInButton(
        busy: busy,
        submit: submit,
        label: remove ? 'Remove all passkeys' : 'Add passkey',
      ),
      TextButton(
        onPressed: busy
            ? null
            : () => setState(() {
                remove = !remove;
                notice = null;
                password.clear();
              }),
        child: Text(remove ? 'Cancel' : 'Remove all passkeys'),
      ),
    ],
  );
}
