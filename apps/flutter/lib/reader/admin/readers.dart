import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reader_link.dart';
import '../../data/wordperch_accounts.dart';
import '../../ui/scan_code.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import 'card.dart';
import 'common.dart';
import 'decision.dart';
import 'household_devices.dart';
import 'permissions.dart';
import 'person_ai.dart';
import 'phone_style.dart';
import 'receipt.dart';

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
          await ownerReceipt(
            context,
            title: 'Invitation for $name',
            secondary: context.words.adminCreateAnother,
            content: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SelectableText(code),
                gap(14),
                SelectableText(invitationUrl(api, code)),
                gap(14),
                Text(
                  'Only share with $name. Expires ${dateAt(context, data['expiresAt'] as int?)}.',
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

Future<void> inviteAccount(
  BuildContext context,
  OwnerSectionState page, [
  Json? reader,
]) async {
  final upgrade = reader != null;
  final form = await ownerForm(
    context,
    upgrade ? 'Add sign-in for ${reader['name']}' : 'Invite a WordPerch reader',
    [OwnerField('name', context.words.settingsUsername)],
    ok: context.words.clientCreateInvitation,
    detail: upgrade
        ? 'The reader must be signed in to this account to accept.'
        : 'Use 3–64 letters, numbers, periods, underscores or hyphens.',
  );
  if (form == null || !context.mounted) return;
  final name = form['name']!.trim();
  late String code;
  final created = await page.change(() async {
    code = await WordPerchAccounts(
      page.api,
    ).invite(name, readerId: reader?['id'] as String?);
  });
  if (!created || !context.mounted) return;
  final again = await ownerReceipt(
    context,
    title: 'Invitation for $name',
    secondary: context.words.adminCreateAnother,
    content: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          upgrade
              ? 'Ask this reader to open Settings and choose Add WordPerch sign-in.'
              : 'Choose I have an invitation on the WordPerch sign-in screen.',
        ),
        gap(12),
        if (!upgrade && page.api.server.scheme == 'https') ...[
          Center(
            child: ScanCode(
              accountInvitationUrl(page.api, code),
              'WordPerch invitation QR code',
              side: 176,
            ),
          ),
          gap(12),
          SelectableText(accountInvitationUrl(page.api, code)),
          gap(12),
          const Text('Or enter this code manually'),
        ],
        SelectableText(code),
        gap(12),
        const Text(
          'Share privately. The code works once and expires in one hour.',
        ),
      ],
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
  final sure = await ownerDecision(
    context,
    w.readerCodeAsk(reader['name']),
    w.readerCodeReplaces,
    w.readerCodeMake,
    destructive: true,
  );
  if (sure != true || !context.mounted) return;
  late ({String username, String code}) made;
  final created = await page.change(() async {
    made = await WordPerchAccounts(page.api).code(reader['id'] as String);
  });
  if (!created || !context.mounted) return;
  await ownerReceipt(
    context,
    title: w.readerCodeFor(made.username),
    secondary: w.setupCopy,
    copy: () => unawaited(
      Clipboard.setData(ClipboardData(text: '${made.username}\n${made.code}')),
    ),
    content: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        Text(w.readerCodeHow),
        SelectableText(made.code),
        Text(w.readerCodeOnce),
      ],
    ),
  );
}

class OwnerReaders extends StatelessWidget {
  const OwnerReaders(this.api, {super.key});
  final Api api;
  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.adminReaders, (c, value, page) {
    final all = items(value, 'readers');
    final phone = displayOf(c).mobile;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FutureBuilder(
          future: WordPerchAccounts(api).invitationMethods(),
          builder: (context, status) {
            final methods = status.data;
            if (status.hasError) {
              return Notice(humanError(status.error!), retry: page.reload);
            }
            if (methods == null) return const SizedBox.shrink();
            return OwnerActions([
              if (methods.local)
                (
                  label: 'Invite a WordPerch reader',
                  icon: Icons.person_add_alt,
                  run: () => inviteAccount(c, page),
                ),
              if (methods.kavita)
                (
                  label: methods.local
                      ? 'Invite with Kavita'
                      : context.words.clientInviteReader,
                  icon: Icons.library_books_outlined,
                  run: () => invite(c, page),
                ),
            ]);
          },
        ),
        section(context.words.adminReaders),
        if (all.isEmpty) empty(context.words.clientNoReadersYet),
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
                        if (r['wordPerchAccount'] == true)
                          'WordPerch'
                        else
                          'Kavita',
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
                    actions([
                      if (r['wordPerchAccount'] == false && r['active'] == true)
                        TextButton(
                          onPressed: () => inviteAccount(c, page, r),
                          child: const Text('Invite to WordPerch'),
                        ),
                      if (r['wordPerchAccount'] == true && r['active'] == true)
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
                    if (dateAt(context, d['expiresAt'] as int?) case final at?)
                      'Expires $at',
                  ].join(' · '),
                ]),
              ]),
        ],
      ],
    );
  });
}
