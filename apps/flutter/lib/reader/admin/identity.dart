import 'package:flutter/material.dart';
import 'common.dart';
import 'permissions.dart';

class OwnerIdentity extends StatelessWidget {
  const OwnerIdentity(this.api, {super.key});
  final Api api;
  Future<void> provider(
    BuildContext c,
    Json data,
    OwnerSectionState page,
  ) async {
    final input = await ownerForm(c, 'Identity provider', [
      OwnerField('name', 'Name', value: data['name'] as String? ?? ''),
      OwnerField('issuer', 'Issuer', value: data['issuer'] as String? ?? ''),
      OwnerField(
        'clientId',
        'Client ID',
        value: data['clientId'] as String? ?? '',
      ),
      OwnerField(
        'clientSecret',
        'Client secret',
        secret: true,
        optional: true,
        hint: data['hasSecret'] == true
            ? 'Leave blank to keep the existing secret.'
            : 'Leave blank for a public client.',
      ),
      OwnerField(
        'adminGroups',
        'Administrator groups',
        optional: true,
        value: listText(data['adminGroups']),
        hint: 'Separate with commas. Members may administer this server.',
      ),
      OwnerField(
        'readerGroups',
        'Reader groups',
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
          'Identity provider',
          fixed ? 'Configured in the server environment.' : null,
        ),
        panel([
          if (configured) ...[
            text(data['name'] as String? ?? '', 18, bold: true),
            SelectableText(data['issuer'] as String? ?? ''),
            SelectableText('Client ID  ${data['clientId']}'),
          ],
          if (!fixed) ...[
            const Text('Redirect URI'),
            SelectableText(data['redirectUri'] as String),
            gap(12),
            const Text('Back-channel logout URI'),
            SelectableText(data['logoutUri'] as String),
            actions([
              OutlinedButton(
                onPressed: () => provider(c, data, page),
                child: Text(configured ? 'Edit provider' : 'Add provider'),
              ),
              if (configured)
                TextButton(
                  onPressed: () async {
                    if (await confirm(
                      c,
                      'Remove identity provider?',
                      'Readers will no longer be able to use it for sign-in.',
                      'Remove',
                    )) {
                      await page.send(Operation.removeAdminSignIn);
                    }
                  },
                  child: const Text('Remove'),
                ),
            ]),
          ],
        ]),
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('Sign in with Kavita'),
          value: data['passwordSignIn'] == true,
          onChanged: configured && data['passwordSignInForced'] != true
              ? (on) => page.send(Operation.setPasswordSignIn, body: {'on': on})
              : null,
        ),
        if (data['passwordSignIn'] == false)
          const Text(
            'Use the server recovery code if you lose access to your identity provider.',
          ),
        if (configured) _Groups(page, items(data, 'groups')),
      ],
    );
  });
}

class _Groups extends StatefulWidget {
  const _Groups(this.page, this.groups);
  final OwnerSectionState page;
  final List<Json> groups;
  @override
  State<_Groups> createState() => _GroupsState();
}

class _GroupsState extends State<_Groups> {
  late final rows = [for (final g in widget.groups) Map<String, dynamic>.of(g)];
  bool dirty = false;
  Future<void> add() async {
    final result = await ownerForm(context, 'Add group', const [
      OwnerField('name', 'Group name'),
    ], ok: 'Add group');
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
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      section(
        'Permissions by group',
        'Readers receive the combined permissions of their groups on sign-in. Individual overrides take precedence.',
      ),
      for (final g in rows)
        panel([
          text(g['group'] as String, 18, bold: true),
          Text(
            g['libraries'] == null ? 'All libraries' : listText(g['libraries']),
          ),
          for (final right in accessRights.entries)
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(right.value),
              value: g[right.key] != false,
              onChanged: (v) => setState(() {
                g[right.key] = v;
                dirty = true;
              }),
            ),
          actions([
            TextButton(
              onPressed: () => setState(() {
                rows.remove(g);
                dirty = true;
              }),
              child: const Text('Remove'),
            ),
          ]),
        ]),
      actions([
        TextButton(onPressed: add, child: const Text('Add group')),
        FilledButton(
          onPressed: !dirty || widget.page.busy
              ? null
              : () async {
                  final ok = await widget.page.change(() async {
                    await widget.page.api.call(
                      Operation.setGroupPermissions,
                      body: rows,
                    );
                  });
                  if (ok && mounted) setState(() => dirty = false);
                },
          child: const Text('Save groups'),
        ),
      ]),
    ],
  );
}
