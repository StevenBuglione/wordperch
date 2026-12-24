import 'dart:async';

import 'package:flutter/foundation.dart' show mapEquals;
import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import 'common.dart';
import 'permissions.dart';

class GroupEdits {
  final _key = GlobalKey<_GroupsState>();

  Future<bool> canLeave() async {
    final groups = _key.currentState;
    return groups == null || !groups.dirty || await groups.confirmDiscard();
  }
}

class OwnerIdentity extends StatelessWidget {
  const OwnerIdentity(this.api, {this.edits, super.key});
  final GroupEdits? edits;
  final Api api;
  Future<void> provider(
    BuildContext c,
    Json data,
    OwnerSectionState page,
  ) async {
    final input = await ownerForm(c, c.words.adminIdentityProvider, [
      OwnerField(
        'name',
        c.words.adminName,
        value: data['name'] as String? ?? '',
      ),
      OwnerField(
        'issuer',
        c.words.adminIssuer,
        value: data['issuer'] as String? ?? '',
      ),
      OwnerField(
        'clientId',
        c.words.adminClientId,
        value: data['clientId'] as String? ?? '',
      ),
      OwnerField(
        'clientSecret',
        c.words.adminClientSecret,
        secret: true,
        optional: true,
        hint: data['hasSecret'] == true
            ? 'Leave blank to keep the existing secret.'
            : 'Leave blank for a public client.',
      ),
      OwnerField(
        'adminGroups',
        c.words.adminAdminGroups,
        optional: true,
        value: listText(data['adminGroups']),
        hint: 'Separate with commas. Members may administer this server.',
      ),
      OwnerField(
        'readerGroups',
        c.words.adminReaderGroups,
        optional: true,
        value: listText(data['readerGroups']),
        hint: 'Separate with commas.',
      ),
    ]);
    if (input == null || !c.mounted) return;
    final secret = input.remove('clientSecret');
    await page.send(
      Operation.setAdminSignIn,
      body: {
        ...input,
        if (secret != null && secret.isNotEmpty) 'clientSecret': secret,
        'roleClaim': data['roleClaim'] ?? 'groups',
        for (final key in ['adminGroups', 'readerGroups'])
          key: splitWords(input[key]!),
      },
    );
  }

  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.adminSignIn, (c, data, page) {
    final fixed = data['source'] == 'environment',
        configured = data['source'] != null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(
          context.words.adminIdentityProvider,
          fixed ? 'Configured in the server environment.' : null,
        ),
        panel([
          if (configured) ...[
            text(data['name'] as String? ?? '', 17, bold: true),
            if (data['issuer'] case final String issuer
                when issuer.trim().isNotEmpty)
              SelectableText(issuer),
            if (data['clientId'] case final String id when id.trim().isNotEmpty)
              SelectableText('Client ID  $id'),
          ],
          if (!fixed) ...[
            Text(context.words.adminRedirectUri),
            SelectableText(data['redirectUri'] as String),
            gap(12),
            Text(context.words.clientBackChannelLogoutURI),
            SelectableText(data['logoutUri'] as String),
            actions([
              OutlinedButton(
                onPressed: () => provider(c, data, page),
                child: Text(
                  configured
                      ? context.words.clientEditProvider
                      : context.words.clientAddProvider,
                ),
              ),
              if (configured)
                TextButton(
                  style: destructiveStyle(context),
                  onPressed: () async {
                    if (await confirm(
                      c,
                      context.words.clientRemoveIdentityProvider,
                      context.words.clientReadersWillNoLongerBeAbleTo,
                      context.words.commonRemove,
                      destructive: true,
                    )) {
                      await page.send(Operation.removeAdminSignIn);
                    }
                  },
                  child: Text(context.words.commonRemove),
                ),
            ]),
          ],
        ]),
        panel([
          OwnerToggle(
            title: context.words.accessPasswordSignIn,
            subtitle: context.words.accessPasswordScope,
            value: data['passwordSignIn'] == true,
            onChanged: configured && data['passwordSignInForced'] != true
                ? (on) =>
                      page.send(Operation.setPasswordSignIn, body: {'on': on})
                : null,
          ),
          if (data['passwordSignIn'] == false)
            Text(context.words.clientUseTheServerRecoveryCodeIfYou),
        ]),
        if (configured) _Groups(page, items(data, 'groups'), key: edits?._key),
      ],
    );
  });
}

class _Groups extends StatefulWidget {
  const _Groups(this.page, this.groups, {super.key});
  final OwnerSectionState page;
  final List<Json> groups;
  @override
  State<_Groups> createState() => _GroupsState();
}

class _GroupsState extends State<_Groups> {
  late final rows = [for (final g in widget.groups) Map<String, dynamic>.of(g)];
  bool dirty = false;
  final removed = <Json>{};
  bool leaving = false;

  Future<void> leave() async {
    if (await confirmDiscard() && mounted && Navigator.canPop(context)) {
      Navigator.pop(context);
    }
  }

  Future<bool> confirmDiscard() async {
    if (leaving || widget.page.busy) return false;
    leaving = true;
    final discard = await confirm(
      context,
      context.words.commonDiscardChanges,
      context.words.clientPendingGroups,
      context.words.commonDiscard,
      destructive: true,
    );
    leaving = false;
    return mounted && discard;
  }

  Future<void> add() async {
    final result = await ownerForm(context, context.words.adminAddGroup, [
      OwnerField('name', context.words.clientGroupName),
    ], ok: context.words.adminAddGroup);
    if (!mounted || result == null) return;
    final name = result['name']!;
    if (rows.any((g) => g['group'] == name)) return;
    setState(() {
      rows.add({
        'group': name,
        for (final permission in accessRights.keys) permission: true,
      });
      dirty = true;
    });
  }

  @override
  Widget build(BuildContext context) => PopScope<Object?>(
    canPop: !dirty,
    onPopInvokedWithResult: (didPop, _) {
      if (!didPop && dirty) unawaited(leave());
    },
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(
          context.words.adminPermissionsByGroup,
          'Readers receive the combined permissions of their groups on sign-in. Individual overrides take precedence.',
        ),
        if (dirty)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: text(
                context.words.clientPendingGroups,
                16,
                color: Tones.of(context).secondary,
                phone: PhoneText.second,
              ),
            ),
          ),
        for (final g in rows)
          if (removed.contains(g))
            panel([
              text(g['group'] as String, 18, bold: true, phone: PhoneText.body),
              text(
                context.words.clientPendingRemoval,
                16,
                color: Tones.of(context).secondary,
                phone: PhoneText.second,
              ),
              TextButton(
                onPressed: () => setState(() {
                  removed.remove(g);
                  dirty =
                      removed.isNotEmpty ||
                      rows.length != widget.groups.length ||
                      rows.indexed.any(
                        (entry) =>
                            !mapEquals(entry.$2, widget.groups[entry.$1]),
                      );
                }),
                child: Text(context.words.notesProposalUndo),
              ),
            ])
          else
            panel([
              text(g['group'] as String, 17, bold: true),
              Text(
                g['libraries'] == null
                    ? context.words.adminAllLibraries
                    : listText(g['libraries']),
              ),
              for (final right in accessRights.entries)
                OwnerToggle(
                  title: right.value,
                  value: g[right.key] != false,
                  onChanged: (v) => setState(() {
                    g[right.key] = v;
                    dirty = true;
                  }),
                ),
              actions([
                TextButton(
                  style: destructiveStyle(context),
                  onPressed: () => setState(() {
                    removed.add(g);
                    dirty = true;
                  }),
                  child: Text(context.words.commonRemove),
                ),
              ]),
            ]),
        actions([
          TextButton(onPressed: add, child: Text(context.words.adminAddGroup)),
          FilledButton(
            onPressed: !dirty || widget.page.busy
                ? null
                : () async {
                    final ok = await widget.page.change(() async {
                      await widget.page.api.call(
                        Operation.setGroupPermissions,
                        body: rows.where((g) => !removed.contains(g)).toList(),
                      );
                    });
                    if (ok && mounted) {
                      setState(() {
                        rows.removeWhere(removed.contains);
                        removed.clear();
                        dirty = false;
                      });
                    }
                  },
            child: Text(context.words.adminSaveGroups),
          ),
        ]),
      ],
    ),
  );
}
