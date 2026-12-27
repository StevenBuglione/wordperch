import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/takes_keyboard.dart';
import 'components.dart';
import 'i18n/language.dart';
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
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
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
      setState(() => noticeSaid = (w) => w.settingsPasskeyPasswordNeeded);
      return;
    }
    FocusScope.of(context).unfocus();
    password.clear();
    setState(() {
      busy = true;
      noticeSaid = null;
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
        toast(
          context,
          remove
              ? context.words.settingsPasskeysRemoved
              : context.words.settingsPasskeyAdded,
        );
      }
    } on Object catch (error) {
      if (mounted) {
        setState(
          () => noticeSaid = (w) => error is ApiFailure && error.status == 429
              ? w.settingsPasskeyWait
              : w.settingsPasskeyFailed,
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
        remove
            ? context.words.settingsPasskeysRemoveAsk
            : context.words.settingsPasskeyAddTitle,
        24,
        bold: true,
        phone: PhoneText.heading,
        heading: true,
      ),
      gap(12),
      Text(
        remove
            ? context.words.settingsPasskeysRemoveNote
            : context.words.settingsPasskeyAddNote,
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
            decoration: phoneCredential(
              context,
              context.words.settingsWordperchPassword,
            ),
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
        label: remove
            ? context.words.settingsPasskeysRemove
            : context.words.settingsPasskeyAdd,
      ),
      TextButton(
        onPressed: busy
            ? null
            : () => setState(() {
                remove = !remove;
                noticeSaid = null;
                password.clear();
              }),
        child: Text(
          remove
              ? context.words.commonCancel
              : context.words.settingsPasskeysRemove,
        ),
      ),
    ],
  );
}
