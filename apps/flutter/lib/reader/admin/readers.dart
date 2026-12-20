import 'package:flutter/material.dart';

import '../../data/reader_link.dart';
import '../i18n/language.dart';
import 'common.dart';
import 'permissions.dart';
import 'phone_style.dart';

export '../../data/reader_link.dart' show invitationUrl;

Future<void> invite(BuildContext context, OwnerSectionState page) async {
  final api = page.api;
  bool again = true;
  while (again) {
    if (!context.mounted) return;
    final form = await ownerForm(
      context,
      context.words.clientInviteReader,
      [OwnerField('name', context.words.adminInviteUsername)],
      ok: context.words.clientCreateInvitation,
      detail: context.words.adminInviteUsernameHelp,
    );
    if (form == null || !context.mounted) return;
    final name = form['name']!;
    if (name.length > 80) {
      toast(context, context.words.clientUseUpTo80Characters);
      return;
    }
    try {
      late final Json data;
      final created = await page.change(() async {
        data = await api.get(
          Operation.inviteReader,
          body: {'upstreamName': name},
        );
      });
      if (!created || !context.mounted) return;
      final code = data['code'] as String;
      again =
          await showDialog<bool>(
            context: context,
            builder: (c) => AlertDialog(
              scrollable: true,
              title: Text('Invitation for $name'),
              content: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SelectableText(code),
                  gap(14),
                  SelectableText(invitationUrl(api, code)),
                  gap(14),
                  Text(
                    'Only share with $name. Expires ${dateAt(data['expiresAt'] as int?)}.',
                  ),
                ],
              ),
              actions: [
                TextButton(
                  onPressed: () => Navigator.pop(c, false),
                  child: Text(context.words.commonDone),
                ),
                TextButton(
                  onPressed: () => Navigator.pop(c, true),
                  child: Text(context.words.adminCreateAnother),
                ),
              ],
            ),
          ) ??
          false;
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
      return;
    }
  }
}

class OwnerReaders extends StatelessWidget {
  const OwnerReaders(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) =>
      OwnerSection(api, Operation.adminReaders, (c, value, page) {
        final all = items(value, 'readers');
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            OwnerAction(
              context.words.clientInviteReader,
              Icons.person_add_alt,
              () => invite(c, page),
            ),
            section(context.words.adminReaders),
            if (all.isEmpty) Text(context.words.clientNoReadersYet),
            FutureBuilder<Reply>(
              future: api.call(Operation.adminIntelligenceUsage),
              builder: (_, snapshot) {
                final usage = {
                  for (final entry in snapshot.data?.objects ?? <Json>[])
                    entry['reader']: entry['usage'] as Json,
                };
                return Column(
                  children: [
                    for (final r in all)
                      panel([
                        text(r['name'] as String, 18, bold: true),
                        Text(
                          [
                            if (r['active'] == false)
                              'Removed'
                            else if (r['signedIn'] == true)
                              'Signed in'
                            else
                              'Invited',
                            r['oidcLinked'] == true
                                ? 'Kavita or identity provider'
                                : 'Kavita',
                            '${items(r, 'devices').length} devices',
                            if (usage[r['id']] case final totals?)
                              usageLabel(totals),
                          ].join(' · '),
                        ),
                        actions([
                          TextButton(
                            onPressed: () async {
                              final child = ReaderPermissions(
                                api,
                                r['id'] as String,
                                r['name'] as String,
                              );
                              if (MediaQuery.sizeOf(c).width < 680) {
                                await showPanel<void>(c, child);
                              } else {
                                await showDialog<void>(
                                  context: c,
                                  builder: (_) => Dialog(
                                    alignment: Alignment.centerRight,
                                    insetPadding: const EdgeInsets.all(16),
                                    child: ConstrainedBox(
                                      constraints: const BoxConstraints(
                                        maxWidth: 476,
                                      ),
                                      child: SingleChildScrollView(
                                        padding: const EdgeInsets.all(24),
                                        child: child,
                                      ),
                                    ),
                                  ),
                                );
                              }
                              if (page.mounted) await page.reload();
                            },
                            child: Text(context.words.adminPermissions),
                          ),
                        ]),
                      ]),
                  ],
                );
              },
            ),
            section(context.words.settingsSectionDevices),
            if (all.every((r) => items(r, 'devices').isEmpty))
              Text(context.words.clientNoPairedDevices),
            for (final r in all)
              for (final d in items(r, 'devices'))
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(d['name'] as String),
                  subtitle: Text(
                    '${r['name']} · Expires ${dateAt(d['expiresAt'] as int?)}',
                  ),
                ),
          ],
        );
      });
}
