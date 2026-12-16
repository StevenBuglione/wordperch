import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/offline/platform_store.dart';
import '../../data/offline/storage.dart';
import '../../data/vault.dart';
import '../../kit.dart';
import '../account_controls.dart';
import '../components.dart';
import '../library_session.dart';
import '../session_host.dart';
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
    return Subpage(
      'Connected accounts',
      Pending(
        request,
        (list) => ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Semantics(
              header: true,
              child: text('On your server', tv ? 27 : 18, bold: true),
            ),
            gap(12),
            if (list.kavita case final entry?)
              VaultRow(widget.session, entry, reload, list: list)
            else if (list.acceptsKavita && !tv)
              ListTile(
                title: const Text('Kavita account'),
                subtitle: const Text('Not linked'),
                trailing: const Text('Link'),
                onTap: () async {
                  if (await _edit(context, vault, list)) reload();
                },
              ),
            gap(12),
            text(
              tv
                  ? 'Manage on your phone or the web.'
                  : 'Your server keeps these encrypted and never shows them again, to you or its owner.${widget.session.reader.canAsk ? ' AI accounts are under Intelligence.' : ''}',
              tv ? 24 : 15,
              color: muted,
              height: 1.4,
            ),
          ],
        ),
        retry: tv ? null : reload,
      ),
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
    return ListTile(
      title: Text(entry.title),
      subtitle: Text(
        entry.kavita ? status : '$status · Not offered by your server',
      ),
      trailing: readOnly ? null : const Icon(Icons.chevron_right),
      onTap: readOnly
          ? null
          : () async {
              if (await showPage<bool>(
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
    if (busy ||
        !await confirmChange(
          context,
          kavita
              ? 'Remove your Kavita account?'
              : 'Remove your ${entry.title}?',
          kavita
              ? 'WordPerch can’t reach your library without it, so you’ll be signed out on every device. Sign in with Kavita to link it again.'
              : 'WordPerch stops using it right away. Removing it here doesn’t cancel it at ${entry.title.split(' ').first}.',
          'Remove',
        ) ||
        !mounted) {
      return;
    }
    setState(() => busy = true);
    try {
      await widget.vault.remove(entry);
      if (kavita) {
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
    } catch (e) {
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
    return PopScope(
      canPop: !busy,
      child: Subpage(
        entry.title,
        ListView(
          padding: const EdgeInsets.all(20),
          children: [
            ListTile(title: const Text('Status'), subtitle: Text(entry.status)),
            ListTile(
              title: const Text('Last used'),
              subtitle: Text(
                entry.lastUsed == null ? 'Not yet' : ago(entry.lastUsed!),
              ),
            ),
            if (entry.label case final name?)
              ListTile(title: const Text('Name'), subtitle: Text(name)),
            Padding(
              padding: const EdgeInsets.all(16),
              child: text(detail, 16, color: muted, height: 1.4),
            ),
            if (replace)
              ListTile(
                title: const Text('Replace'),
                onTap: busy
                    ? null
                    : () async {
                        final saved = await _edit(context, widget.vault, list!);
                        if (saved && context.mounted) {
                          Navigator.pop(context, true);
                        }
                      },
              ),
            ListTile(
              title: Text(
                'Remove',
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
              onTap: busy ? null : remove,
            ),
            if (busy) const LinearProgressIndicator(),
          ],
        ),
      ),
    );
  }
}

Future<bool> _edit(
  BuildContext context,
  ReaderVault vault,
  VaultList list,
) async =>
    await showDialog<bool>(
      context: context,
      builder: (c) => _KeyDialog(vault, list),
    ) ==
    true;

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
    } catch (e) {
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
  Widget build(BuildContext context) => PopScope(
    canPop: !busy,
    child: AlertDialog(
      scrollable: true,
      title: const Text('Kavita account'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(_purpose),
          gap(18),
          TextField(
            controller: field,
            autofocus: true,
            readOnly: busy,
            obscureText: true,
            autocorrect: false,
            enableSuggestions: false,
            enableIMEPersonalizedLearning: false,
            autofillHints: null,
            decoration: const InputDecoration(labelText: 'Kavita Auth Key'),
            onSubmitted: (_) => save(),
          ),
          gap(12),
          const Text(_storage),
          if (error != null) Semantics(liveRegion: true, child: Text(error!)),
        ],
      ),
      actions: [
        TextButton(
          onPressed: busy ? null : () => Navigator.pop(context, false),
          child: const Text('Cancel'),
        ),
        ValueListenableBuilder(
          valueListenable: field,
          builder: (c, v, _) => FilledButton(
            onPressed: busy || v.text.trim().isEmpty ? null : save,
            child: Text(busy ? 'Checking…' : 'Save'),
          ),
        ),
      ],
    ),
  );
}
