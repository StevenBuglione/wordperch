import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart' show items;
import '../../data/reader_grants.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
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
    if (api.isDisplay || !agents && kind == ReaderGrant.agent) {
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
            PhoneGroup([
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(20, 4, 8, 0),
                child: CopyValue(address, store.address),
              ),
            ], footer: help),
            GrantForm(store, list, change),
            if (!list.entries.any(GrantSummary.live))
              AccountGroup(
                switch (kind) {
                  ReaderGrant.app => context.words.settingsYourReadingApps,
                  ReaderGrant.agent => context.words.settingsYourAgentsList,
                  ReaderGrant.script => context.words.settingsYourKeys,
                },
                [PhoneRow(context.words.settingsNoneYet)],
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
                    PhoneRow(
                      item['label'] as String,
                      subtitle:
                          '${item['revokedAt'] != null ? context.words.settingsApiKeyRevoked : context.words.settingsApiKeyExpired} · ${_summary(context, kind, item)}',
                    ),
                ],
              ),
            if (kind == ReaderGrant.script && agents)
              PhoneGroup([
                PhoneRow(
                  context.words.settingsAgents,
                  subtitle: context.words.clientConnectAnAIAppOverMCP,
                  onTap: () => openPreference<void>(
                    context,
                    GrantPage(api, ReaderGrant.agent, agents: agents),
                  ),
                ),
              ]),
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
      PhoneRow(_summary(context, kind, entry)),
      if (kind == ReaderGrant.agent)
        PhoneToggle(
          context.words.settingsAllowChanges,
          entry['allowChanges'] == true,
          (value) => change(() => store.change(id, value)),
          subtitle: context.words.settingsAllowChangesNote,
        ),
      if (kind == ReaderGrant.script) ...[
        PhoneRow(
          context.words.settingsApiKeyCan,
          subtitle: [
            for (final scope in entry['scopes'] as List)
              scopeNames(context.words)[scope] ?? scope,
          ].join(', '),
        ),
        if (entry['libraries'] case final List<Object?> ids)
          PhoneRow(
            context.words.settingsLibraries,
            subtitle: [
              for (final id in ids)
                snapshot.libraries[id] ??
                    context.words.connectLibraryUnavailable,
            ].join(', '),
          ),
      ],
      if (kind != ReaderGrant.app)
        for (final recent in items(entry, 'recent').take(3))
          PhoneRow(
            kind == ReaderGrant.agent
                ? recent['summary'] as String
                : '${recent['method']} ${recent['path']}',
            subtitle: [
              if (kind == ReaderGrant.script) recent['status'],
              kind == ReaderGrant.agent
                  ? ago(context.words, recent['at'] as int)
                  : activityDate(context, recent['at'] as int),
            ].join(' · '),
          ),
      SettingsItem(
        kind.revocation(context.words),
        action: SettingAction.destructive,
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
