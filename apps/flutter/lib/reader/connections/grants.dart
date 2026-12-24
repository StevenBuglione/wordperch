import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart' show items;
import '../../data/reader_grants.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import 'activity.dart';
import 'copy.dart';
import 'form.dart';

class GrantPage extends StatelessWidget {
  const GrantPage(this.api, this.kind, {required this.agents, super.key});
  final Api api;
  final ReaderGrant kind;
  final bool agents;
  @override
  Widget build(BuildContext context) {
    if (api.isDisplay ||
        displayOf(context).couch ||
        (!agents && kind == ReaderGrant.agent)) {
      return Subpage(
        context.words.settingsSectionLibrary,
        Notice(context.words.clientUnavailableOnThisDevice),
      );
    }
    final store = ReaderGrants(api, kind);
    return AccountPanel<GrantSummary>(kind.title, store.load, (
      context,
      list,
      change,
    ) {
      final (address, help) = switch (kind) {
        ReaderGrant.app => (
          'OPDS catalog',
          'Add this catalog to your reading app, then sign in with the username and password made below. Other apps don’t sync your place with WordPerch.',
        ),
        ReaderGrant.agent => (
          'MCP address',
          'Add this as a remote MCP server in your AI app and send the token made below as a Bearer token.',
        ),
        ReaderGrant.script => (
          'API address',
          'Send requests here with the key made below as a Bearer token.',
        ),
      };
      return SingleChildScrollView(
        padding: flowInsets(context, const EdgeInsets.all(18)),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 24),
              child: Column(
                children: [CopyValue(address, store.address), Text(help)],
              ),
            ),
            GrantForm(store, list, change),
            if (!list.entries.any(GrantSummary.live))
              AccountGroup(
                switch (kind) {
                  ReaderGrant.app => 'Your reading apps',
                  ReaderGrant.agent => 'Your agents',
                  ReaderGrant.script => 'Your keys',
                },
                [ListTile(title: Text(context.words.settingsNoneYet))],
              ),
            for (final entry in list.entries.where(GrantSummary.live))
              _ActiveGrant(store, list, entry, change),
            if (list.entries.any((item) => !GrantSummary.live(item)))
              AccountGroup(
                kind == ReaderGrant.script
                    ? context.words.settingsRevokedExpired
                    : context.words.settingsRevokedApp,
                [
                  for (final item in list.entries.where(
                    (item) => !GrantSummary.live(item),
                  ))
                    ListTile(
                      title: Text(item['label'] as String),
                      subtitle: Text(
                        '${item['revokedAt'] != null ? 'Revoked' : 'Expired'} · ${_summary(kind, item)}',
                      ),
                    ),
                ],
              ),
            if (kind == ReaderGrant.script && agents)
              ListTile(
                title: Text(context.words.settingsAgents),
                subtitle: Text(context.words.clientConnectAnAIAppOverMCP),
                trailing: const WpGlyph(Icons.chevron_right),
                onTap: () => openPreference<void>(
                  context,
                  GrantPage(api, ReaderGrant.agent, agents: agents),
                ),
              ),
          ],
        ),
      );
    });
  }
}

String _summary(ReaderGrant kind, Json item) {
  final latest = items(item, 'recent').firstOrNull;
  return [
    if (kind == ReaderGrant.app) item['login'] else 'Ending ${item['hint']}',
    if (item['lastUsedAt'] case final int at)
      'Last used ${kind == ReaderGrant.script ? activityDate(at) : ago(at)}'
    else
      'Not used yet',
    if (kind == ReaderGrant.app) ...[
      '${item['downloads'] ?? 0} downloads',
      if (latest != null) latest['title'],
    ],
    if (kind == ReaderGrant.agent) '${item['changes'] ?? 0} changes',
    if (kind == ReaderGrant.script) ...[
      '${item['uses'] ?? 0} requests',
      if (item['expiresAt'] case final int expiry)
        'Expires ${activityDate(expiry)}'
      else
        'No expiry',
    ],
  ].join(' · ');
}

class _ActiveGrant extends StatelessWidget {
  const _ActiveGrant(this.store, this.snapshot, this.entry, this.change);
  final ReaderGrants store;
  final GrantSummary snapshot;
  final Json entry;
  final ChangeGrants change;
  @override
  Widget build(BuildContext context) {
    final kind = store.kind,
        id = entry['id'] as String,
        label = entry['label'] as String;
    final detail = switch (kind) {
      ReaderGrant.app =>
        'That app won’t be able to browse or download your books.',
      ReaderGrant.agent => 'That agent won’t be able to reach your library.',
      ReaderGrant.script =>
        'Scripts using this key will be refused from their next request.',
    };
    return AccountGroup(label, [
      ListTile(title: Text(_summary(kind, entry))),
      if (kind == ReaderGrant.agent)
        SwitchListTile.adaptive(
          title: Text(context.words.settingsAllowChanges),
          subtitle: Text(context.words.settingsAllowChangesNote),
          value: entry['allowChanges'] == true,
          onChanged: (value) => change(() => store.change(id, value)),
        ),
      if (kind == ReaderGrant.script) ...[
        ListTile(
          title: Text(context.words.settingsApiKeyCan),
          subtitle: Text(
            [
              for (final scope in entry['scopes'] as List)
                scopeNames[scope] ?? scope,
            ].join(', '),
          ),
        ),
        if (entry['libraries'] case final List<Object?> ids)
          ListTile(
            title: Text(context.words.settingsLibraries),
            subtitle: Text(
              [
                for (final id in ids)
                  snapshot.libraries[id] ?? 'Library unavailable',
              ].join(', '),
            ),
          ),
      ],
      if (kind != ReaderGrant.app)
        for (final recent in items(entry, 'recent').take(3))
          ListTile(
            title: Text(
              kind == ReaderGrant.agent
                  ? recent['summary'] as String
                  : '${recent['method']} ${recent['path']}',
            ),
            subtitle: Text(
              [
                if (kind == ReaderGrant.script) recent['status'],
                kind == ReaderGrant.agent
                    ? ago(recent['at'] as int)
                    : activityDate(recent['at'] as int),
              ].join(' · '),
            ),
          ),
      ListTile(
        title: Text('Revoke ${kind.field}'),
        trailing: const WpGlyph(Icons.link_off),
        onTap: () async {
          if (await confirmChange(
            context,
            'Revoke $label?',
            detail,
            context.words.settingsRevoke,
          )) {
            await change(() => store.revoke(id));
          }
        },
      ),
    ]);
  }
}
