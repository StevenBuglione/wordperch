import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/vault.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../linked_libraries.dart';
import '../server/settings_list.dart';
import '../session_host.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'activity.dart' show ago;
import 'kavita_form.dart';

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
            : widget.session.reader.canAsk
            ? context.words.connectVaultNoteAi
            : context.words.settingsVaultNote;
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
              context.words.kavitaConnect,
              onTap: () async {
                if (await openKavitaForm(context, vault, list)) reload();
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
                      27,
                      bold: true,
                      phone: PhoneText.body,
                    ),
                  ),
                  gap(12),
                  ...entries,
                  gap(12),
                  text(note, 24, color: muted, height: 1.4),
                ],
        );
      }, retry: tv ? null : reload),
    );
  }
}

String credentialTitle(ReaderStrings w, VaultEntry entry) =>
    switch ((entry.kind, entry.provider)) {
      ('library', 'kavita') => w.settingsCredentialAccount('Kavita'),
      ('library', _) => w.settingsCredentialLibrary,
      (_, 'codex') => w.settingsCredentialSignIn('ChatGPT'),
      (_, 'openrouter' || 'openai') => w.settingsCredentialKey(entry.service),
      _ => entry.title,
    };

class VaultRow extends StatelessWidget {
  const VaultRow(
    this.session,
    this.entry,
    this.reload, {
    this.list,
    this.manage = true,
    this.leading,
    super.key,
  });
  final Widget? leading;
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
    final w = context.words;
    final status = w.settingsCredentialSummary(
      credentialStatus(w, entry.state),
      used == null ? w.settingsNotUsedYet : w.settingsLastUsed(ago(w, used)),
    );
    final detail = entry.kavita ? status : w.settingsNotOffered(status);
    final open = readOnly ? null : () => unawaited(_open(context));
    if (leading case final tile?) {
      return SettingsLine(
        credentialTitle(w, entry),
        detail: detail,
        leading: tile,
        open: open,
      );
    }
    return SettingsItem(
      credentialTitle(w, entry),
      detail: detail,
      disclose: !readOnly,
      onTap: open,
    );
  }

  Future<void> _open(BuildContext context) async {
    final changed = await openPreference<bool>(
      context,
      _Detail(
        session,
        ReaderVault(session.api, session.reader.id),
        entry,
        list,
      ),
    );
    if (changed == true) reload();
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
    if (busy ||
        !await confirmChange(
          context,
          (w) => kavita
              ? w.settingsRemoveKavitaTitle
              : w.settingsRemoveCredentialTitle(credentialTitle(w, entry)),
          (w) =>
              kavita ? w.kavitaRemoveNote : w.connectRemoveNote(entry.service),
          (w) => w.commonRemove,
        ) ||
        !mounted) {
      return;
    }
    setState(() => busy = true);
    try {
      await holdPage(context, () => widget.vault.remove(entry));
      if (!mounted) return;
      if (kavita) {
        SessionHost.finish(context);
      } else {
        leavePage(context, true);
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
        ? context.words.settingsNoLongerOffered(entry.service)
        : switch (entry.state) {
            'needs_relink' when replace =>
              context.words.settingsCredentialRejected('Kavita'),
            'expired' when replace =>
              context.words.settingsCredentialExpiredNote,
            _ => context.words.connectKavitaPurpose,
          };
    final phone = displayOf(context).mobile;
    final w = context.words;
    final details = [
      SettingsItem(w.settingsStatus, detail: credentialStatus(w, entry.state)),
      SettingsItem(
        w.settingsLastUsedTitle,
        detail: entry.lastUsed == null
            ? w.settingsNotYet
            : ago(w, entry.lastUsed!),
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
                  final saved = await openKavitaForm(
                    context,
                    widget.vault,
                    list!,
                  );
                  if (saved && context.mounted) leavePage(context, true);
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
        credentialTitle(w, entry),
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
    final linked = await openKavitaForm(context, vault, current);
    if (linked) session.sendWaiting();
    return linked;
  } on Object catch (error) {
    if (context.mounted) toast(context, humanError(error));
    return false;
  }
}

String credentialStatus(ReaderStrings w, String state) => switch (state) {
  'expired' => w.settingsCredentialExpired,
  'needs_relink' => w.settingsCredentialRelink,
  'linked' => w.settingsCredentialLinked,
  _ => w.settingsUnavailable,
};
