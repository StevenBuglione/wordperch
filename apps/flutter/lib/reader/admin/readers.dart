import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reader_link.dart';
import '../../data/wordperch_accounts.dart';
import '../../domain/account_rules.dart';
import '../../ui/readable_text.dart';
import '../../ui/scan_code.dart';
import '../../ui/spoken_barrier.dart';
import '../i18n/language.dart';
import 'common.dart';
import 'decision.dart';
import 'permissions.dart';
import 'receipt.dart';

export '../../data/reader_link.dart' show invitationUrl;

int withoutUsername(List<Json> readers) => readers
    .where((r) => r['active'] == true && r['wordPerchAccount'] != true)
    .length;

Future<void> inviteAccount(BuildContext context, OwnerSectionState page) async {
  final w = context.words;
  final form = await ownerForm(
    context,
    (w) => w.readerInviteTitle,
    [OwnerField('name', (w) => w.settingsUsername)],
    ok: (w) => w.clientCreateInvitation,
    detail: (w) => w.setupPhoneNameRule,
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
      (w) => w.readerCodeAsk(name),
      (w) => '${w.readerTold(name)}\n\n${w.readerCodeReplaces}',
      (w) => w.readerCodeMake,
      destructive: true,
    );
    if (sure != true || !context.mounted) return;
  } else {
    final form = await ownerForm(
      context,
      (w) => w.readerCodeMake,
      [
        OwnerField(
          'name',
          (w) => w.settingsUsername,
          value: suggestedUsername(name),
        ),
      ],
      ok: (w) => w.readerCodeMake,
      detail: (w) => '${w.readerTold(name)}\n\n${w.readerCodeFirst(name)}',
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
          ReadableText(url),
        ],
        ReadableText(code),
        Text(w.readerCodeOnce),
      ],
    );
  }
}

Future<void> openPermissions(BuildContext context, Api api, Json reader) {
  final child = ReaderPermissions(
    api,
    reader['id'] as String,
    reader['name'] as String,
  );
  if (MediaQuery.sizeOf(context).width < 680) {
    return showPanel<void>(context, child);
  }
  return showSpokenDialog<void>(
    context: context,
    builder: (_) => Dialog(
      alignment: Alignment.centerRight,
      insetPadding: const EdgeInsets.all(16),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 476),
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: child,
        ),
      ),
    ),
  );
}
