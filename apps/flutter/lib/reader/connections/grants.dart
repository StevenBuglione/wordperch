import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart' show items;
import '../../data/reader_grants.dart';
import '../../ui/unbroken.dart';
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
        (w) => w.settingsSectionLibrary,
        Notice(context.words.clientUnavailableOnThisDevice),
      );
    }
    final store = ReaderGrants(api, kind);
    return AccountPanel<GrantSummary>(kind.title(context.words), store.load, (
      context,
      list,
      change,
    ) {
      final (address, help) = switch (kind) {
        ReaderGrant.app => (
          context.words.settingsOpdsCatalog,
          context.words.connectCatalogNote,
        ),
        ReaderGrant.agent => (
          context.words.settingsMcpAddress,
          context.words.connectMcpNote,
        ),
        ReaderGrant.script => (
          context.words.settingsApiAddress,
          context.words.settingsApiAddressNote,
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
                  ReaderGrant.app => context.words.settingsYourReadingApps,
                  ReaderGrant.agent => context.words.settingsYourAgentsList,
                  ReaderGrant.script => context.words.settingsYourKeys,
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
                        '${item['revokedAt'] != null ? context.words.settingsApiKeyRevoked : context.words.settingsApiKeyExpired} · ${_summary(context, kind, item)}',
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

String _counted(String Function(int, Object?) words, Object? count) {
  final n = count as int? ?? 0;
  return words(n, n);
}

String _summary(BuildContext context, ReaderGrant kind, Json item) {
  final w = context.words;
  final latest = items(item, 'recent').firstOrNull;
  return [
    if (kind == ReaderGrant.app)
      item['login']
    else
      w.connectEnding(item['hint']),
    if (item['lastUsedAt'] case final int at)
      w.settingsLastUsed(
        kind == ReaderGrant.script ? activityDate(context, at) : ago(w, at),
      )
    else
      w.settingsNotUsedYet,
    if (kind == ReaderGrant.app) ...[
      _counted(w.settingsDownloadsCount, item['downloads']),
      if (latest != null) latest['title'],
    ],
    if (kind == ReaderGrant.agent)
      _counted(w.settingsChangesCount, item['changes']),
    if (kind == ReaderGrant.script) ...[
      _counted(w.adminKeyRequests, item['uses']),
      if (item['expiresAt'] case final int expiry)
        w.adminKeyExpiresOn(activityDate(context, expiry))
      else
        w.settingsApiKeyNoExpiry,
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
    return AccountGroup(label, [
      ListTile(title: Text(_summary(context, kind, entry))),
      if (kind == ReaderGrant.agent)
        SwitchListTile.adaptive(
          title: Text(context.words.settingsAllowChanges),
          subtitle: Unbroken.of(
            context,
            Text(context.words.settingsAllowChangesNote),
          ),
          value: entry['allowChanges'] == true,
          onChanged: (value) => change(() => store.change(id, value)),
        ),
      if (kind == ReaderGrant.script) ...[
        ListTile(
          title: Text(context.words.settingsApiKeyCan),
          subtitle: Text(
            [
              for (final scope in entry['scopes'] as List)
                scopeNames(context.words)[scope] ?? scope,
            ].join(', '),
          ),
        ),
        if (entry['libraries'] case final List<Object?> ids)
          ListTile(
            title: Text(context.words.settingsLibraries),
            subtitle: Text(
              [
                for (final id in ids)
                  snapshot.libraries[id] ??
                      context.words.connectLibraryUnavailable,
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
                    ? ago(context.words, recent['at'] as int)
                    : activityDate(context, recent['at'] as int),
              ].join(' · '),
            ),
          ),
      ListTile(
        title: Text(kind.revocation(context.words)),
        trailing: const WpGlyph(Icons.link_off),
        onTap: () async {
          if (await confirmChange(
            context,
            (w) => w.settingsRevokeTitle(label),
            (w) => switch (kind) {
              ReaderGrant.app => w.connectRevokeAppNote,
              ReaderGrant.agent => w.connectRevokeAgentNote,
              ReaderGrant.script => w.connectRevokeKeyNote,
            },
            (w) => w.settingsRevoke,
          )) {
            await change(() => store.revoke(id));
          }
        },
      ),
    ]);
  }
}
