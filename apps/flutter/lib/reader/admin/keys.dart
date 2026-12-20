import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../i18n/language.dart';
import '../settings/phone_choice.dart';
import 'common.dart';

class OwnerKeys extends StatefulWidget {
  const OwnerKeys(this.api, {super.key});
  final Api api;
  @override
  State<OwnerKeys> createState() => _OwnerKeysState();
}

class _OwnerKeysState extends State<OwnerKeys> {
  int? lifetime = 90;
  final label = TextEditingController();
  @override
  void dispose() {
    label.dispose();
    super.dispose();
  }

  Future<void> create(OwnerSectionState page) async {
    final name = label.text.trim().isEmpty ? 'Script' : label.text.trim();
    await page.change(() async {
      final value = await widget.api.get(
        Operation.adminApiKeyCreate,
        body: {
          'label': name,
          'scopes': ['admin'],
          'expiresInDays': ?lifetime,
        },
      );
      if (!mounted) return;
      label.clear();
      await showDialog<void>(
        context: context,
        barrierDismissible: false,
        builder: (c) => AlertDialog(
          scrollable: true,
          title: Text('Key for $name'),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(context.words.clientCopyItIntoYourScriptNowYour),
              gap(12),
              SelectableText(value['secret'] as String),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Clipboard.setData(
                ClipboardData(text: value['secret'] as String),
              ),
              child: Text(context.words.adminCopyKey),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(c),
              child: Text(context.words.commonDone),
            ),
          ],
        ),
      );
    });
  }

  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(widget.api, Operation.adminApiKeysList, (c, data, page) {
    final keys = items(data, 'keys');
    final lifetimes = {
      30: context.words.adminKey_30Days,
      90: context.words.adminKey_90Days,
      365: context.words.adminKey_1Year,
      0: context.words.adminKeyNoExpiry,
    };
    bool active(Json k) => k['revokedAt'] == null && k['expired'] != true;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        panel([
          text(context.words.clientNewAdministratorKey, 18, bold: true),
          Text(context.words.clientThisKeyGrantsServerAdministratorAccessKeep),
          TextField(
            controller: label,
            maxLength: 60,
            decoration: InputDecoration(
              labelText: context.words.adminName,
              hintText: context.words.clientUptimeMonitor,
            ),
          ),
          if (displayOf(c).readerChrome)
            PhoneChoice(
              context.words.settingsExpires,
              lifetimes,
              lifetime ?? 0,
              (n) => setState(() => lifetime = n == 0 ? null : n),
            )
          else
            actions([
              for (final x in lifetimes.entries)
                ChoiceChip(
                  label: Text(x.value),
                  selected: x.key == (lifetime ?? 0),
                  onSelected: (_) =>
                      setState(() => lifetime = x.key == 0 ? null : x.key),
                ),
            ]),
          gap(12),
          actions([
            OutlinedButton(
              onPressed: page.busy ? null : () => create(page),
              child: Text(context.words.adminMakeKey),
            ),
          ]),
        ]),
        for (final live in [true, false])
          if (live || keys.any((k) => !active(k))) ...[
            section(
              live ? context.words.adminYourKeys : context.words.adminKeysEnded,
            ),
            if (live && !keys.any(active))
              Text(context.words.clientNoActiveKeys),
            for (final key in keys.where((k) => active(k) == live))
              panel([
                text(key['label'] as String, 18, bold: true),
                Text(
                  [
                    'Ending ${key['hint']}',
                    if (key['revokedAt'] != null)
                      'Revoked ${dateAt(key['revokedAt'] as int?)}'
                    else if (key['expiresAt'] != null)
                      '${live ? "Expires" : "Expired"} ${dateAt(key['expiresAt'] as int?)}'
                    else
                      'No expiry',
                    if (key['lastUsedAt'] != null)
                      'Last used ${dateAt(key['lastUsedAt'] as int?)}'
                    else
                      'Not used yet',
                    '${key['uses'] ?? 0} requests',
                  ].join(' · '),
                ),
                for (final use in items(key, 'recent').take(3))
                  Text(
                    '${use['method']} ${use['path']} · ${use['status']} · ${dateAt(use['at'] as int?)}',
                  ),
                if (live)
                  actions([
                    TextButton(
                      style: destructiveStyle(context),
                      onPressed: () async {
                        if (await confirm(
                          c,
                          'Revoke ${key['label']}?',
                          context.words.clientScriptsUsingThisKeyWillLoseAccess,
                          context.words.adminRevoke,
                          destructive: true,
                        )) {
                          await page.send(
                            Operation.adminApiKeyRevoke,
                            id: key['id'] as String?,
                          );
                        }
                      },
                      child: Text(context.words.adminRevoke),
                    ),
                  ]),
              ]),
          ],
      ],
    );
  });
}
