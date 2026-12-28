import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../../ui/whole_label.dart';
import '../i18n/language.dart';
import '../settings/phone_choice.dart';
import 'agent_access.dart';
import 'common.dart';
import 'receipt.dart';

class OwnerKeys extends StatefulWidget {
  const OwnerKeys(this.api, {this.takeAgentCode, super.key});
  final Api api;
  final String? Function()? takeAgentCode;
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
    final name = label.text.trim().isEmpty
        ? context.words.adminKeyDefaultName
        : label.text.trim();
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
      await ownerReceipt(
        context,
        title: context.words.adminKeyFor(name),
        dismissible: false,
        secondary: context.words.adminCopyKey,
        copy: () =>
            Clipboard.setData(ClipboardData(text: value['secret'] as String)),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(context.words.clientCopyItIntoYourScriptNowYour),
            gap(12),
            ReadableText(value['secret'] as String),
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
        AgentEntry(
          widget.api,
          takeCode: widget.takeAgentCode,
          approved: page.reload,
        ),
        panel([
          text(context.words.clientNewAdministratorKey, 17, bold: true),
          Text(context.words.clientThisKeyGrantsServerAdministratorAccessKeep),
          TextField(
            controller: label,
            maxLength: 60,
            decoration: InputDecoration(
              counterText: '',
              labelText: context.words.adminName,
              hintText: context.words.clientUptimeMonitor,
            ),
          ),
          if (displayOf(c).mobile)
            PhoneChoice(
              context.words.settingsExpires,
              lifetimes,
              lifetime ?? 0,
              (n) => setState(() => lifetime = n == 0 ? null : n),
              inset: false,
            )
          else
            actions([
              for (final x in lifetimes.entries)
                ChoiceChip(
                  label: FitLine(Text(x.value)),
                  selected: x.key == (lifetime ?? 0),
                  onSelected: (_) =>
                      setState(() => lifetime = x.key == 0 ? null : x.key),
                ),
            ]),
          gap(12),
          if (displayOf(c).mobile)
            FilledButton(
              onPressed: page.busy ? null : () => create(page),
              child: Text(context.words.adminMakeKey),
            )
          else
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
              empty(context.words.clientNoActiveKeys),
            for (final key in keys.where((k) => active(k) == live))
              panel([
                text(key['label'] as String, 17, bold: true),
                Text(
                  [
                    context.words.connectEnding(key['hint']),
                    if (key['revokedAt'] != null)
                      context.words.adminKeyRevokedOn(
                        dateAt(context, key['revokedAt'] as int?),
                      )
                    else if (key['expiresAt'] != null)
                      (live
                          ? context.words.adminKeyExpiresOn
                          : context.words.adminKeyExpiredOn)(
                        dateAt(context, key['expiresAt'] as int?),
                      )
                    else
                      context.words.adminKeyNoExpiry,
                    if (key['lastUsedAt'] != null)
                      context.words.settingsLastUsed(
                        dateAt(context, key['lastUsedAt'] as int?),
                      )
                    else
                      context.words.settingsNotUsedYet,
                    if (key['uses'] as int? ?? 0 case final uses)
                      context.words.adminKeyRequests(uses, uses),
                  ].join(' · '),
                ),
                for (final use in items(key, 'recent').take(3))
                  Text(
                    '${use['method']} ${use['path']} · ${use['status']} · ${dateAt(context, use['at'] as int?)}',
                  ),
                if (live)
                  actions([
                    TextButton(
                      style: destructiveStyle(context),
                      onPressed: () async {
                        if (await confirm(
                          c,
                          (w) => w.settingsRevokeTitle(key['label']),
                          (w) => w.clientScriptsUsingThisKeyWillLoseAccess,
                          (w) => w.adminRevoke,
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
