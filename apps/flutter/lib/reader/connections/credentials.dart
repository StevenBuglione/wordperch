import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/offline/platform_store.dart';
import '../../data/offline/storage.dart';
import '../../data/vault.dart';
import '../../kit.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../linked_libraries.dart';
import '../session_host.dart';
import '../settings/form_sheet.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'activity.dart' show ago;

const _purpose =
    'WordPerch reads your library with your Kavita Auth Key. You’ll find it in Kavita under Settings, Account.';
const _storage =
    'Your server keeps it encrypted. WordPerch won’t show it again.';

class ConnectedAccounts extends StatefulWidget {
  const ConnectedAccounts(this.session, {super.key});
  final LibrarySession session;
  @override
  State<ConnectedAccounts> createState() => _ConnectedAccountsState();
}

class _ConnectedAccountsState extends State<ConnectedAccounts> {
  late final vault = ReaderVault(widget.session.api, widget.session.reader.id);
  late Future<VaultList> request = vault.list();
  void reload() {
    if (mounted) setState(() => request = vault.list());
  }

  @override
  Widget build(BuildContext context) {
    final tv = vault.api.isDisplay || displayOf(context).couch;
    return PreferencePage.flowing(
      context.words.settingsSectionAccounts,
      (context) => Pending(request, (list) {
        final note = tv
            ? context.words.settingsManageElsewhere
            : 'Your server keeps these encrypted and never shows them again, to you or its owner.${widget.session.reader.canAsk ? ' AI accounts have their own page in Settings.' : ''}';
        final entries = [
          if (!tv)
            SettingsItem(
              context.words.settingsYourLibraries,
              disclose: true,
              onTap: () async {
                await openPreference<void>(
                  context,
                  LibraryAccounts(widget.session),
                );
                reload();
              },
            ),
          if (list.kavita case final entry?)
            VaultRow(widget.session, entry, reload, list: list)
          else if (list.acceptsKavita && !tv)
            SettingsItem(
              context.words.clientKavitaAccount,
              detail: context.words.settingsNotLinked,
              value: context.words.settingsLink,
              onTap: () async {
                if (await _edit(context, vault, list)) reload();
              },
            ),
        ];
        return ListView(
          padding: accountInsets(context) + HeadingRoom.inset(context),
          children: displayOf(context).mobile
              ? [
                  PhoneGroup(
                    entries,
                    title: context.words.settingsOnYourServer,
                    footer: note,
                  ),
                ]
              : [
                  Semantics(
                    header: true,
                    child: text(
                      context.words.settingsOnYourServer,
                      tv ? 27 : 18,
                      bold: true,
                      phone: PhoneText.body,
                    ),
                  ),
                  gap(12),
                  ...entries,
                  gap(12),
                  text(note, tv ? 24 : 15, color: muted, height: 1.4),
                ],
        );
      }, retry: tv ? null : reload),
    );
  }
}

class VaultRow extends StatelessWidget {
  const VaultRow(
    this.session,
    this.entry,
    this.reload, {
    this.list,
    this.manage = true,
    super.key,
  });
  final LibrarySession session;
  final VaultEntry entry;
  final VaultList? list;
  final VoidCallback reload;
  final bool manage;
  @override
  Widget build(BuildContext context) {
    final readOnly =
        !manage ||
        session.api.isDisplay ||
        displayOf(context).couch ||
        session.offline;
    final used = entry.lastUsed;
    final status =
        '${entry.status} · ${used == null ? 'Not used yet' : 'Last used ${ago(used)}'}';
    return SettingsItem(
      entry.title,
      detail: entry.kavita ? status : '$status · Not offered by your server',
      disclose: !readOnly,
      onTap: readOnly
          ? null
          : () async {
              if (await openPreference<bool>(
                    context,
                    _Detail(
                      session,
                      ReaderVault(session.api, session.reader.id),
                      entry,
                      list,
                    ),
                  ) ==
                  true) {
                reload();
              }
            },
    );
  }
}

class _Detail extends StatefulWidget {
  const _Detail(this.session, this.vault, this.entry, this.list);
  final LibrarySession session;
  final ReaderVault vault;
  final VaultEntry entry;
  final VaultList? list;
  @override
  State<_Detail> createState() => _DetailState();
}

class _DetailState extends State<_Detail> {
  bool busy = false;
  Future<void> remove() async {
    final entry = widget.entry;
    final kavita = entry.kavita;
    final personal = widget.session.reader.wordPerchAccount;
    if (busy ||
        !await confirmChange(
          context,
          kavita
              ? context.words.settingsRemoveKavitaTitle
              : 'Remove your ${entry.title}?',
          kavita
              ? personal
                    ? context.words.accessDisconnectPrimary
                    : context.words.clientWordPerchCanTReachYourLibraryWithout
              : 'WordPerch stops using it right away. Removing it here doesn’t cancel it at ${entry.title.split(' ').first}.',
          context.words.commonRemove,
        ) ||
        !mounted) {
      return;
    }
    setState(() => busy = true);
    try {
      await widget.vault.remove(entry, keepAccount: personal);
      if (kavita && personal) {
        if (mounted) SessionHost.finish(context);
      } else if (kavita) {
        try {
          await widget.session.alerts.forget(revoked: true);
          if (platformStore() case final store?) {
            await rememberOwner(store, null);
          }
        } finally {
          if (mounted) SessionHost.finish(context);
        }
      } else if (mounted) {
        Navigator.pop(context, true);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final entry = widget.entry, list = widget.list;
    final replace = entry.kavita && list?.acceptsKavita == true;
    final detail = !entry.kavita
        ? 'Your server no longer offers ${entry.title.split(' ').first}, so nothing uses this. Remove it if you don’t need it.'
        : switch (entry.state) {
            'needs_relink' when replace =>
              'Kavita stopped accepting this. Replace it to keep using it.',
            'expired' when replace =>
              'This has expired. Replace it to keep using it.',
            _ => _purpose,
          };
    final phone = displayOf(context).mobile;
    final w = context.words;
    final details = [
      SettingsItem(w.settingsStatus, detail: entry.status),
      SettingsItem(
        w.settingsLastUsedTitle,
        detail: entry.lastUsed == null
            ? w.settingsNotYet
            : ago(entry.lastUsed!),
      ),
      if (entry.label case final name?)
        SettingsItem(w.settingsName, detail: name),
    ];
    final actions = [
      if (replace)
        SettingsItem(
          w.settingsReplace,
          action: SettingAction.perform,
          onTap: busy
              ? null
              : () async {
                  final saved = await _edit(context, widget.vault, list!);
                  if (saved && context.mounted) Navigator.pop(context, true);
                },
        ),
      if (phone)
        SettingsItem(
          w.commonRemove,
          action: SettingAction.destructive,
          onTap: busy ? null : remove,
        )
      else
        ListTile(
          title: Text(
            w.commonRemove,
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
          onTap: busy ? null : remove,
        ),
    ];
    return PopScope(
      canPop: !busy,
      child: PreferencePage.flowing(
        entry.title,
        (context) => ListView(
          padding: accountInsets(context) + HeadingRoom.inset(context),
          children: [
            if (phone) ...[
              PhoneGroup(details, footer: detail),
              PhoneGroup(actions),
            ] else ...[
              ...details,
              Padding(
                padding: const EdgeInsets.all(16),
                child: text(
                  detail,
                  16,
                  color: muted,
                  height: 1.4,
                  phone: PhoneText.second,
                ),
              ),
              ...actions,
            ],
            if (busy) const LinearProgressIndicator(),
          ],
        ),
      ),
    );
  }
}

Future<bool> connectReaderLibrary(
  BuildContext context,
  LibrarySession session,
) async {
  final vault = ReaderVault(session.api, session.reader.id);
  try {
    final current = await vault.list();
    if (!context.mounted || !current.acceptsKavita) return false;
    return await _edit(context, vault, current);
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
    return false;
  }
}

Future<bool> _edit(
  BuildContext context,
  ReaderVault vault,
  VaultList list,
) async {
  final form = _KeyDialog(vault, list);
  return await (displayOf(context).mobile
          ? showPhoneForm(context, form)
          : showDialog<bool>(context: context, builder: (_) => form)) ==
      true;
}

class _KeyDialog extends StatefulWidget {
  const _KeyDialog(this.vault, this.list);
  final ReaderVault vault;
  final VaultList list;
  @override
  State<_KeyDialog> createState() => _KeyDialogState();
}

class _KeyDialogState extends State<_KeyDialog> {
  final field = TextEditingController();
  bool busy = false;
  String? error;
  @override
  void dispose() {
    field.clear();
    field.dispose();
    super.dispose();
  }

  Future<void> save() async {
    if (busy || field.text.trim().isEmpty) return;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      await widget.vault.linkKavita(widget.list, field.text);
      if (mounted) {
        field.clear();
        Navigator.pop(context, true);
      }
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          busy = false;
          error = switch (e is ApiFailure ? e.code : '') {
            'invalid_credential' =>
              'That wasn’t accepted. Check it and try again.',
            'upstream_identity_changed' =>
              'That key belongs to another Kavita account. Use the one for the account you signed in with.',
            _ => humanError(e),
          };
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final phone = displayOf(context).mobile;
    final w = context.words;
    final input = TextField(
      controller: field,
      autofocus: !phone,
      readOnly: busy,
      obscureText: true,
      autocorrect: false,
      enableSuggestions: false,
      enableIMEPersonalizedLearning: false,
      autofillHints: null,
      style: phone ? type(17, color: Tones.of(context).ink) : null,
      decoration: phone
          ? preferenceInput(context, w.settingsKavitaAuthKey)
          : InputDecoration(labelText: context.words.settingsKavitaAuthKey),
      onSubmitted: (_) => save(),
    );
    if (phone) {
      return ValueListenableBuilder(
        valueListenable: field,
        builder: (c, v, _) => PhoneForm(
          w.clientKavitaAccount,
          [
            Padding(
              padding: const EdgeInsets.fromLTRB(6, 0, 6, 22),
              child: text(_purpose, 15, color: muted, height: 1.35),
            ),
            PhoneGroup(
              [
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 20,
                    vertical: 4,
                  ),
                  child: Semantics(
                    label: w.settingsKavitaAuthKey,
                    child: input,
                  ),
                ),
              ],
              elevated: true,
              footer: _storage,
            ),
          ],
          busy: busy,
          submit: busy ? w.settingsChecking : w.commonSave,
          onSave: v.text.trim().isEmpty ? null : save,
          error: error,
        ),
      );
    }
    return PopScope(
      canPop: !busy,
      child: AlertDialog(
        scrollable: true,
        title: Text(context.words.clientKavitaAccount),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(_purpose),
            gap(18),
            input,
            gap(12),
            const Text(_storage),
            if (error != null) Semantics(liveRegion: true, child: Text(error!)),
          ],
        ),
        actions: [
          TextButton(
            onPressed: busy ? null : () => Navigator.pop(context, false),
            child: Text(context.words.commonCancel),
          ),
          ValueListenableBuilder(
            valueListenable: field,
            builder: (c, v, _) => FilledButton(
              onPressed: busy || v.text.trim().isEmpty ? null : save,
              child: Text(
                busy
                    ? context.words.settingsChecking
                    : context.words.commonSave,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
