import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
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
              const Text(
                'Copy it into your script now. Your server keeps only a fingerprint.',
              ),
              gap(12),
              SelectableText(value['secret'] as String),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Clipboard.setData(
                ClipboardData(text: value['secret'] as String),
              ),
              child: const Text('Copy key'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(c),
              child: const Text('Done'),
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
    bool active(Json k) => k['revokedAt'] == null && k['expired'] != true;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        panel([
          text('New administrator key', 18, bold: true),
          const Text(
            'This key grants server administrator access. Keep it private.',
          ),
          TextField(
            controller: label,
            maxLength: 60,
            decoration: const InputDecoration(
              labelText: 'Name',
              hintText: 'Uptime monitor',
            ),
          ),
          actions([
            for (final x in const <int?, String>{
              30: '30 days',
              90: '90 days',
              365: '1 year',
              null: 'No expiry',
            }.entries)
              ChoiceChip(
                label: Text(x.value),
                selected: x.key == lifetime,
                onSelected: (_) => setState(() => lifetime = x.key),
              ),
          ]),
          gap(12),
          actions([
            OutlinedButton(
              onPressed: page.busy ? null : () => create(page),
              child: const Text('Make key'),
            ),
          ]),
        ]),
        for (final live in [true, false])
          if (live || keys.any((k) => !active(k))) ...[
            section(live ? 'Your keys' : 'Revoked and expired'),
            if (live && !keys.any(active)) const Text('No active keys.'),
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
                      onPressed: () async {
                        if (await confirm(
                          c,
                          'Revoke ${key['label']}?',
                          'Scripts using this key will lose access.',
                          'Revoke',
                        )) {
                          await page.send(
                            Operation.adminApiKeyRevoke,
                            id: key['id'] as String?,
                          );
                        }
                      },
                      child: const Text('Revoke'),
                    ),
                  ]),
              ]),
          ],
      ],
    );
  });
}
