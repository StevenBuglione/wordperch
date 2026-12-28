import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reader_grants.dart';
import '../../ui/unbroken.dart';
import '../../ui/whole_label.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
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
  Widget build(BuildContext context) => AccountGroup(
    kind.creation(context.words),
    [
      Padding(
        padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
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
        SwitchListTile.adaptive(
          value: allow,
          onChanged: (v) => setState(() => allow = v),
          title: Unbroken.of(context, Text(context.words.settingsAllowChanges)),
          subtitle: Unbroken.of(
            context,
            Text(context.words.clientLetsTheAgentMakeChanges),
          ),
        ),
      if (kind == ReaderGrant.script) ...[
        for (final entry in scopeNames(context.words).entries)
          _choice(entry, scopes),
        Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(context.words.settingsExpires),
              Wrap(
                spacing: 8,
                children: [
                  for (final entry in <int?, String>{
                    30: context.words.settingsApiKeyDays_30,
                    90: context.words.settingsApiKeyDays_90,
                    365: context.words.settingsApiKeyYear,
                    null: context.words.settingsApiKeyNoExpiry,
                  }.entries)
                    ChoiceChip(
                      label: FitLine(Text(entry.value)),
                      selected: days == entry.key,
                      onSelected: (_) => setState(() => days = entry.key),
                    ),
                ],
              ),
            ],
          ),
        ),
        if (widget.snapshot.libraries.length > 1) ...[
          SwitchListTile.adaptive(
            title: Text(context.words.settingsAllLibraries),
            subtitle: Text(context.words.settingsApiKeyLibrariesNote),
            value: all,
            onChanged: (v) => setState(() => all = v),
          ),
          if (!all)
            for (final entry in widget.snapshot.libraries.entries)
              _choice(entry, libraries),
        ],
      ],
      Padding(
        padding: const EdgeInsets.all(16),
        child: Align(
          alignment: Alignment.centerRight,
          child: OutlinedButton(
            onPressed: create,
            child: Text(kind.make(context.words)),
          ),
        ),
      ),
    ],
  );
  Widget _choice(MapEntry<String, String> entry, Set<String> selected) =>
      SwitchListTile.adaptive(
        title: Unbroken.of(context, Text(entry.value)),
        value: selected.contains(entry.key),
        onChanged: (on) => setState(() {
          if (on) {
            selected.add(entry.key);
          } else {
            selected.remove(entry.key);
          }
        }),
      );
}
