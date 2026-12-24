import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reader_link.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/account_rules.dart';
import '../../domain/person_role.dart';
import '../../ui/scan_code.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import 'card.dart';
import 'common.dart';
import 'decision.dart';
import 'household_devices.dart';
import 'permissions.dart';
import 'person_ai.dart';
import 'person_role.dart';
import 'phone_style.dart';
import 'receipt.dart';

export '../../data/reader_link.dart' show invitationUrl;

int withoutUsername(List<Json> readers) => readers
    .where((r) => r['active'] == true && r['wordPerchAccount'] != true)
    .length;

Future<void> inviteAccount(BuildContext context, OwnerSectionState page) async {
  final w = context.words;
  final form = await ownerForm(
    context,
    w.readerInviteTitle,
    [OwnerField('name', w.settingsUsername)],
    ok: w.clientCreateInvitation,
    detail: w.setupPhoneNameRule,
  );
  if (form == null || !context.mounted) return;
  final name = form['name']!.trim();
  late String code;
  final created = await page.change(() async {
    code = await WordPerchAccounts(page.api).invite(name);
  });
  if (!created || !context.mounted) return;
  final again = await ownerReceipt(
    context,
    title: w.setupPhoneInvited(name),
    secondary: w.adminCreateAnother,
    content: _Code(
      page.api,
      code,
      note: w.readerInviteHow,
      link: page.api.server.scheme == 'https',
    ),
  );
  if (again == true && context.mounted) await inviteAccount(context, page);
}

Future<void> giveSignInCode(
  BuildContext context,
  OwnerSectionState page,
  Json reader,
) async {
  final w = context.words;
  final name = reader['name'] as String;
  String? username;
  if (reader['wordPerchAccount'] == true) {
    final sure = await ownerDecision(
      context,
      w.readerCodeAsk(name),
      '${w.readerTold(name)}\n\n${w.readerCodeReplaces}',
      w.readerCodeMake,
      destructive: true,
    );
    if (sure != true || !context.mounted) return;
  } else {
    final form = await ownerForm(
      context,
      w.readerCodeMake,
      [OwnerField('name', w.settingsUsername, value: suggestedUsername(name))],
      ok: w.readerCodeMake,
      detail: '${w.readerTold(name)}\n\n${w.readerCodeFirst(name)}',
    );
    if (form == null || !context.mounted) return;
    username = form['name']!.trim();
  }
  late ({String username, String code}) made;
  final created = await page.change(() async {
    made = await WordPerchAccounts(
      page.api,
    ).code(reader['id'] as String, username: username);
  });
  if (!created || !context.mounted) return;
  await ownerReceipt(
    context,
    title: w.readerCodeFor(made.username),
    secondary: w.setupCopy,
    copy: () => unawaited(
      Clipboard.setData(ClipboardData(text: '${made.username}\n${made.code}')),
    ),
    content: _Code(page.api, made.code, note: w.readerCodeHow),
  );
}

class _Code extends StatelessWidget {
  const _Code(this.api, this.code, {this.note, this.link = false});
  final Api api;
  final String code;
  final String? note;
  final bool link;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final url = accountInvitationUrl(api, code);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        if (note case final line?) Text(line),
        if (link) ...[
          Center(child: ScanCode(url, w.setupPhoneInviteQr, side: 176)),
          SelectableText(url),
        ],
        SelectableText(code),
        Text(w.readerCodeOnce),
      ],
    );
  }
}

class OwnerReaders extends StatelessWidget {
  const OwnerReaders(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) =>
      OwnerSection(api, Operation.adminReaders, (c, value, page) {
        final all = items(value, 'readers');
        final phone = displayOf(c).mobile;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            OwnerActions([
              (
                label: context.words.readerInviteTitle,
                icon: Icons.person_add_alt,
                run: () => inviteAccount(c, page),
              ),
            ]),
            section(context.words.adminReaders),
            if (all.isEmpty) empty(context.words.clientNoReadersYet),
            if (withoutUsername(all) case final waiting when waiting > 0)
              empty(context.words.readersUnnamed(waiting)),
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
                        text(r['name'] as String, 17, bold: true),
                        Text(
                          [
                            if (r['active'] == false)
                              'Removed'
                            else if (r['signedIn'] == true)
                              'Signed in'
                            else
                              'Invited',
                            if (r['wordPerchAccount'] != true)
                              'No WordPerch account yet',
                            if (r['oidcLinked'] == true) 'Identity provider',
                            if (!phone) '${items(r, 'devices').length} devices',
                            if (usage[r['id']] case final totals?)
                              usageLabel(totals),
                          ].join(' · '),
                        ),
                        if (phone && r['active'] != false)
                          PersonAiSwitch(
                            api,
                            r['id'] as String,
                            key: ValueKey((r['id'], page.data)),
                          ),
                        if (phone &&
                            roleCanChange(
                              isAdmin: switch (r['role']) {
                                final String role => role == 'admin',
                                _ => null,
                              },
                              active: r['active'] != false,
                            ))
                          PersonRoleChoice(api, r, page.reload),
                        actions([
                          if (r['active'] == true)
                            TextButton(
                              onPressed: () => giveSignInCode(c, page, r),
                              child: Text(context.words.readerCodeMake),
                            ),
                          TextButton(
                            onPressed: () => openPreference<void>(
                              c,
                              HouseholdDevicesPage(
                                api,
                                r['id'] as String,
                                r['name'] as String,
                              ),
                            ),
                            child: Text(context.words.settingsSectionDevices),
                          ),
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
            if (!phone) ...[
              section(context.words.settingsSectionDevices),
              if (all.every((r) => items(r, 'devices').isEmpty))
                empty(context.words.clientNoPairedDevices),
              for (final r in all)
                for (final d in items(r, 'devices'))
                  panel([
                    CardHeading(d['name'] as String, [
                      [
                        r['name'],
                        if (dateAt(context, d['expiresAt'] as int?)
                            case final at?)
                          'Expires $at',
                      ].join(' · '),
                    ]),
                  ]),
            ],
          ],
        );
      });
}
