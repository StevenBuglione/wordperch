import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reader_grants.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/phone_choice.dart';
import '../settings/phone_rows.dart';
import 'copy.dart';

Map<String, String> scopeNames(ReaderStrings w) => {
  'library:read': w.adminKeyScopeLibraryRead,
  'notes:read': w.adminKeyScopeNotesRead,
  'notes:write': w.adminKeyScopeNotesWrite,
  'progress:read': w.adminKeyScopeProgressRead,
};

extension GrantLabels on ReaderGrant {
  String title(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.settingsReadingApps,
    ReaderGrant.agent => w.settingsAgents,
    ReaderGrant.script => w.settingsApiKeys,
  };
  String secretLabel(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.settingsPassword,
    ReaderGrant.agent => w.settingsToken,
    ReaderGrant.script => w.settingsKey,
  };
  String secretFor(ReaderStrings w, String name) => switch (this) {
    ReaderGrant.app => w.settingsPasswordFor(name),
    ReaderGrant.agent => w.settingsTokenFor(name),
    ReaderGrant.script => w.settingsApiKeyFor(name),
  };
  String creation(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.settingsAddReadingApp,
    ReaderGrant.agent => w.settingsAddAgent,
    ReaderGrant.script => w.settingsMakeAKey,
  };
  String make(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.settingsMakePassword,
    ReaderGrant.agent => w.settingsMakeToken,
    ReaderGrant.script => w.settingsMakeKey,
  };
  String revocation(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.connectRevokePassword,
    ReaderGrant.agent => w.settingsRevokeToken,
    ReaderGrant.script => w.settingsRevokeKey,
  };
  String fallback(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.settingsReadingAppDefault,
    ReaderGrant.agent => w.settingsAgentDefault,
    ReaderGrant.script => w.settingsApiKeyDefaultName,
  };
  String placeholder(ReaderStrings w) => switch (this) {
    ReaderGrant.app => w.connectExampleApp,
    ReaderGrant.agent => w.connectExampleAgent,
    ReaderGrant.script => w.connectExampleScript,
  };
}

typedef ChangeGrants = Future<void> Function(Future<GrantSummary> Function());

class GrantForm extends StatefulWidget {
  const GrantForm(this.store, this.snapshot, this.change, {super.key});
  final ReaderGrants store;
  final GrantSummary snapshot;
  final ChangeGrants change;
  @override
  State<GrantForm> createState() => _GrantFormState();
}

class _GrantFormState extends State<GrantForm> {
  final label = TextEditingController();
  bool allow = false, all = true;
  final scopes = {'library:read'};
  final libraries = <String>{};
  int? days = 90;
  ReaderGrant get kind => widget.store.kind;
  @override
  void dispose() {
    label.dispose();
    super.dispose();
  }

  Future<void> create() async {
    final name = label.text.trim().isEmpty
        ? kind.fallback(context.words)
        : label.text.trim();
    final Json body = {'label': name};
    if (kind == ReaderGrant.agent) body['allowChanges'] = allow;
    if (kind == ReaderGrant.script) {
      if (scopes.isEmpty) {
        return toast(context, context.words.settingsApiKeyNoScopes);
      }
      final chosen = widget.snapshot.libraries.keys
          .where(libraries.contains)
          .toList();
      if (!all && chosen.isEmpty) {
        return toast(context, context.words.settingsApiKeyNoLibraries);
      }
      body.addAll({
        'scopes': scopeNames(
          context.words,
        ).keys.where(scopes.contains).toList(),
        'libraries': all ? null : chosen,
        'expiresInDays': days,
      });
    }
    final store = widget.store;
    await widget.change(() async {
      final once = await store.issue(body);
      if (mounted) {
        label.clear();
        setState(() => allow = false);
        await revealOnce(
          context,
          kind.secretFor(context.words, name),
          kind.secretLabel(context.words),
          once.secret,
          login: once.login,
        );
      }
      return store.load();
    });
  }

  @override
  Widget build(BuildContext context) =>
      AccountGroup(kind.creation(context.words), [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
          child: TextField(
            controller: label,
            maxLength: 60,
            decoration: InputDecoration(
              labelText: context.words.settingsName,
              hintText: kind.placeholder(context.words),
              counterText: '',
            ),
            onSubmitted: (_) => create(),
          ),
        ),
        if (kind == ReaderGrant.agent)
          PhoneToggle(
            context.words.settingsAllowChanges,
            allow,
            (v) => setState(() => allow = v),
            subtitle: context.words.clientLetsTheAgentMakeChanges,
          ),
        if (kind == ReaderGrant.script) ...[
          for (final entry in scopeNames(context.words).entries)
            _choice(entry, scopes),
          PhoneChoice<int>(
            context.words.settingsExpires,
            {
              30: context.words.settingsApiKeyDays_30,
              90: context.words.settingsApiKeyDays_90,
              365: context.words.settingsApiKeyYear,
              0: context.words.settingsApiKeyNoExpiry,
            },
            days ?? 0,
            (n) => setState(() => days = n == 0 ? null : n),
          ),
          if (widget.snapshot.libraries.length > 1) ...[
            PhoneToggle(
              context.words.settingsAllLibraries,
              all,
              (v) => setState(() => all = v),
              subtitle: context.words.settingsApiKeyLibrariesNote,
            ),
            if (!all)
              for (final entry in widget.snapshot.libraries.entries)
                _choice(entry, libraries),
          ],
        ],
        Padding(
          padding: const EdgeInsets.all(16),
          child: FilledButton(
            onPressed: create,
            child: Text(kind.make(context.words)),
          ),
        ),
      ]);
  Widget _choice(MapEntry<String, String> entry, Set<String> selected) =>
      PhoneToggle(
        entry.value,
        selected.contains(entry.key),
        (on) => setState(() {
          if (on) {
            selected.add(entry.key);
          } else {
            selected.remove(entry.key);
          }
        }),
      );
}
