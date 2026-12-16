import 'package:flutter/material.dart';
import 'common.dart';

class OwnerFeedback extends StatelessWidget {
  const OwnerFeedback(this.api, {super.key});
  final Api api;
  Future<void> reply(BuildContext c, OwnerSectionState page, Json item) async {
    final values = await ownerForm(c, 'Reply to ${item['reader']}', [
      const OwnerField('body', 'Reply', multiline: true),
      if (item['bookId'] != null)
        const OwnerField(
          'chapter',
          'Wait until chapter',
          optional: true,
          hint: 'Leave blank to send immediately.',
        ),
    ], ok: 'Send reply');
    if (!c.mounted || values == null) return;
    final wait = values['chapter'] ?? '';
    final chapter = int.tryParse(wait);
    if (wait.isNotEmpty && (chapter == null || chapter <= 0)) {
      toast(c, 'Enter a chapter number above zero.');
      return;
    }
    await page.send(
      Operation.postAdminFeedbackIdReply,
      id: item['id'] as String?,
      body: {'body': values['body'], 'upToChapter': ?chapter},
    );
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminFeedback,
    (c, value, page) {
      final all = items(value, 'items');
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (all.isEmpty) const Text('No feedback yet.'),
          for (final item in all)
            panel([
              text('${item['reader']} · ${item['state']}', 17, bold: true),
              Text(
                [
                  item['kind'],
                  item['bookTitle'],
                  dateAt(item['createdAt'] as int?),
                ].nonNulls.join(' · '),
              ),
              gap(16),
              SelectableText(item['body'] as String),
              if (item['diagnostics'] != null)
                SelectableText(item['diagnostics'] as String),
              if (item['reply'] != null) ...[
                gap(12),
                Text(
                  item['replyUpTo'] == null
                      ? 'Your reply'
                      : 'Held until chapter ${item['replyUpTo']}',
                ),
                Text(item['reply'] as String),
              ],
              gap(10),
              actions([
                TextButton(
                  onPressed: () => reply(c, page, item),
                  child: Text(item['reply'] == null ? 'Reply' : 'Reply again'),
                ),
                for (final mark in {
                  if (item['state'] == 'new') 'read': 'Mark as read',
                  if (item['state'] == 'done')
                    'new': 'Reopen'
                  else
                    'done': 'Mark as done',
                }.entries)
                  TextButton(
                    onPressed: () => page.send(
                      Operation.adminMarkFeedback,
                      id: item['id'] as String?,
                      body: {'state': mark.key},
                    ),
                    child: Text(mark.value),
                  ),
              ]),
            ]),
        ],
      );
    },
  );
}
