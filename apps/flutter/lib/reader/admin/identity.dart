import 'dart:async';

import 'package:flutter/foundation.dart' show mapEquals;
import 'package:material_ui/material_ui.dart';

import '../../ui/leave_page.dart';
import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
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
    final input = await ownerForm(c, (w) => w.adminIdentityProvider, [
      OwnerField(
        'name',
        (w) => w.adminName,
        value: data['name'] as String? ?? '',
      ),
      OwnerField(
        'issuer',
        (w) => w.adminIssuer,
        value: data['issuer'] as String? ?? '',
      ),
      OwnerField(
        'clientId',
        (w) => w.adminClientId,
        value: data['clientId'] as String? ?? '',
      ),
      OwnerField(
        'clientSecret',
        (w) => w.adminClientSecret,
        secret: true,
        optional: true,
        hint: (w) => data['hasSecret'] == true
            ? w.adminProviderKeepSecret
            : w.adminProviderPublic,
      ),
      OwnerField(
        'adminGroups',
        (w) => w.adminAdminGroups,
        optional: true,
        value: listText(data['adminGroups']),
        hint: (w) => w.adminProviderAdmins,
      ),
      OwnerField(
        'readerGroups',
        (w) => w.adminReaderGroups,
        optional: true,
        value: listText(data['readerGroups']),
        hint: (w) => w.adminProviderCommas,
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
          fixed ? context.words.adminProviderFixed : null,
        ),
        panel([
          if (configured) ...[
            text(data['name'] as String? ?? '', 17, bold: true),
            if (data['issuer'] case final String issuer
                when issuer.trim().isNotEmpty)
              ReadableText(issuer),
            if (data['clientId'] case final String id when id.trim().isNotEmpty)
              ReadableText(context.words.adminProviderClient(id)),
          ],
          if (!fixed) ...[
            Text(context.words.adminRedirectUri),
            ReadableText(data['redirectUri'] as String),
            gap(12),
            Text(context.words.clientBackChannelLogoutURI),
            ReadableText(data['logoutUri'] as String),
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
                      (w) => w.clientRemoveIdentityProvider,
                      (w) => w.clientReadersWillNoLongerBeAbleTo,
                      (w) => w.commonRemove,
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
      leavePage(context);
    }
  }

  Future<bool> confirmDiscard() async {
    if (leaving || widget.page.busy) return false;
    leaving = true;
    final discard = await confirm(
      context,
      (w) => w.commonDiscardChanges,
      (w) => w.clientPendingGroups,
      (w) => w.commonDiscard,
      destructive: true,
    );
    leaving = false;
    return mounted && discard;
  }

  Future<void> add() async {
    final result = await ownerForm(context, (w) => w.adminAddGroup, [
      OwnerField('name', (w) => w.clientGroupName),
    ], ok: (w) => w.adminAddGroup);
    if (!mounted || result == null) return;
    final name = result['name']!;
    if (rows.any((g) => g['group'] == name)) return;
    setState(() {
      rows.add({
        'group': name,
        for (final permission in accessRights) permission: true,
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
          context.words.adminGroupsCombined,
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
              for (final right in accessRights)
                OwnerToggle(
                  title: accessRightName(context.words, right),
                  value: g[right] != false,
                  onChanged: (v) => setState(() {
                    g[right] = v;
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
        PhoneGroup([
          SettingsItem(
            context.words.adminAddGroup,
            action: SettingAction.perform,
            onTap: add,
          ),
        ]),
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
      ],
    ),
  );
}
