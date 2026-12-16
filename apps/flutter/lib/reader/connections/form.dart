import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/reader_grants.dart';
import '../account_controls.dart';
import '../components.dart';
import 'copy.dart';

const scopeNames = {
  'library:read': 'Read your library',
  'notes:read': 'Read your notes',
  'notes:write': 'Add and change notes',
  'progress:read': 'Read your progress',
};

extension GrantLabels on ReaderGrant {
  String get title => switch (this) {
    ReaderGrant.app => 'Reading apps',
    ReaderGrant.agent => 'AI agents',
    ReaderGrant.script => 'API keys',
  };
  String get secretLabel => switch (this) {
    ReaderGrant.app => 'Password',
    ReaderGrant.agent => 'Token',
    ReaderGrant.script => 'Key',
  };
  String get creation => switch (this) {
    ReaderGrant.app => 'Add a reading app',
    ReaderGrant.agent => 'Add an agent',
    ReaderGrant.script => 'Make a key',
  };
  String get fallback => switch (this) {
    ReaderGrant.app => 'Reading app',
    ReaderGrant.agent => 'AI agent',
    ReaderGrant.script => 'Script',
  };
  String get placeholder => switch (this) {
    ReaderGrant.app => 'Kitchen tablet',
    ReaderGrant.agent => 'Desk assistant',
    ReaderGrant.script => 'Journal sync',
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
    final name = label.text.trim().isEmpty ? kind.fallback : label.text.trim();
    final Json body = {'label': name};
    if (kind == ReaderGrant.agent) body['allowChanges'] = allow;
    if (kind == ReaderGrant.script) {
      if (scopes.isEmpty) {
        return toast(context, 'Choose at least one thing the key may do.');
      }
      final chosen = widget.snapshot.libraries.keys
          .where(libraries.contains)
          .toList();
      if (!all && chosen.isEmpty) {
        return toast(
          context,
          'Choose at least one library, or turn on All libraries.',
        );
      }
      body.addAll({
        'scopes': scopeNames.keys.where(scopes.contains).toList(),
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
          '${kind.secretLabel} for $name',
          kind.secretLabel,
          once.secret,
          login: once.login,
        );
      }
      return store.load();
    });
  }

  @override
  Widget build(BuildContext context) => AccountGroup(kind.creation, [
    Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
      child: TextField(
        controller: label,
        maxLength: 60,
        decoration: InputDecoration(
          labelText: 'Name',
          hintText: kind.placeholder,
          counterText: '',
        ),
        onSubmitted: (_) => create(),
      ),
    ),
    if (kind == ReaderGrant.agent)
      SwitchListTile.adaptive(
        value: allow,
        onChanged: (v) => setState(() => allow = v),
        title: const Text('Allow changes'),
        subtitle: const Text(
          'Lets the agent add notes and bookmarks. Off, it can only read.',
        ),
      ),
    if (kind == ReaderGrant.script) ...[
      for (final entry in scopeNames.entries) _choice(entry, scopes),
      Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            const Text('Expires'),
            Wrap(
              spacing: 8,
              children: [
                for (final entry in const <int?, String>{
                  30: '30 days',
                  90: '90 days',
                  365: '1 year',
                  null: 'No expiry',
                }.entries)
                  ChoiceChip(
                    label: Text(entry.value),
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
          title: const Text('All libraries'),
          subtitle: const Text(
            'A key limited to some libraries sees nothing in the others.',
          ),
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
          child: Text('Make ${kind.field}'),
        ),
      ),
    ),
  ]);
  Widget _choice(MapEntry<String, String> entry, Set<String> selected) =>
      SwitchListTile.adaptive(
        title: Text(entry.value),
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
