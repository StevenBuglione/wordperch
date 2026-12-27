import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/vault.dart';
import '../../ui/leave_page.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/takes_keyboard.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/form_sheet.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';

Future<bool> openKavitaForm(
  BuildContext context,
  ReaderVault vault,
  VaultList list,
) async {
  final form = KavitaForm(vault, list);
  return await (displayOf(context).mobile
          ? showPhoneForm(context, form)
          : showSpokenDialog<bool>(context: context, builder: (_) => form)) ==
      true;
}

class KavitaForm extends StatefulWidget {
  const KavitaForm(this.vault, this.list, {super.key});
  final ReaderVault vault;
  final VaultList list;
  @override
  State<KavitaForm> createState() => _KavitaFormState();
}

class _KavitaFormState extends State<KavitaForm> {
  final name = TextEditingController(), secret = TextEditingController();
  bool busy = false, byKey = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  bool get ready =>
      secret.text.trim().isNotEmpty && (byKey || name.text.trim().isNotEmpty);

  @override
  void dispose() {
    for (final field in [name, secret]) {
      field.clear();
      field.dispose();
    }
    super.dispose();
  }

  void swap() => setState(() {
    byKey = !byKey;
    secret.clear();
    problemSaid = null;
  });

  Future<void> save() async {
    if (busy || !ready) return;
    FocusScope.of(context).unfocus();
    setState(() {
      busy = true;
      problemSaid = null;
    });
    try {
      await widget.vault.linkKavita(
        widget.list,
        secret.text,
        username: byKey ? null : name.text,
      );
      if (!mounted) return;
      secret.clear();
      leavePage(context, true);
    } on Object catch (e) {
      if (!mounted) return;
      setState(() {
        busy = false;
        problemSaid = (w) => switch (e) {
          ApiFailure(code: 'invalid_credential') => w.kavitaRefused,
          ApiFailure(code: 'upstream_identity_changed') => w.kavitaOtherAccount,
          ApiFailure(code: 'library_account_in_use') => w.kavitaInUse,
          _ => humanError(e),
        };
      });
    }
  }

  List<Widget> _fields(InputDecoration Function(String) look) {
    final w = context.words;
    void typed(String _) => setState(() => problemSaid = null);
    return [
      if (!byKey)
        TakesKeyboard(
          ready: !busy,
          builder: (focus) => TextField(
            controller: name,
            focusNode: focus,
            enabled: !busy,
            autocorrect: false,
            autofillHints: null,
            textInputAction: TextInputAction.next,
            decoration: look(w.settingsUsername),
            onChanged: typed,
          ),
        ),
      TakesKeyboard(
        key: ValueKey(byKey),
        ready: byKey && !busy,
        builder: (focus) => TextField(
          focusNode: focus,
          controller: secret,
          enabled: !busy,
          obscureText: true,
          autocorrect: false,
          enableSuggestions: false,
          enableIMEPersonalizedLearning: false,
          autofillHints: null,
          textInputAction: TextInputAction.go,
          decoration: look(
            byKey ? w.settingsKavitaAuthKey : w.settingsPassword,
          ),
          onChanged: typed,
          onSubmitted: (_) => save(),
        ),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final title = widget.list.kavita == null
        ? w.kavitaConnect
        : w.kavitaReconnect;
    final note = byKey ? w.kavitaKeyNote : w.kavitaPasswordNote;
    final other = byKey ? w.kavitaUsePassword : w.kavitaUseKey;
    if (displayOf(context).mobile) {
      return PhoneForm(
        title,
        [
          PhoneGroup(
            _fields((label) => phoneCredential(context, label)),
            elevated: true,
            footer: note,
          ),
          PhoneGroup([
            SettingsItem(
              other,
              action: SettingAction.perform,
              onTap: busy ? null : swap,
            ),
          ], elevated: true),
        ],
        busy: busy,
        submit: busy ? w.settingsChecking : w.settingsConnect,
        onSave: ready ? save : null,
        error: problem,
      );
    }
    return PopScope(
      canPop: !busy,
      child: AlertDialog(
        scrollable: true,
        title: Text(title),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 12,
          children: [
            ..._fields((label) => InputDecoration(labelText: label)),
            Text(note),
            if (problem case final message?)
              Semantics(liveRegion: true, child: Text(message)),
            TextButton(onPressed: busy ? null : swap, child: Text(other)),
          ],
        ),
        actions: [
          TextButton(
            onPressed: busy ? null : () => Navigator.pop(context, false),
            child: Text(w.commonCancel),
          ),
          FilledButton(
            onPressed: busy || !ready ? null : save,
            child: Text(busy ? w.settingsChecking : w.settingsConnect),
          ),
        ],
      ),
    );
  }
}
