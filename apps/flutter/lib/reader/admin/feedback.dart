import 'package:flutter/material.dart';

import '../i18n/language.dart';
import 'common.dart';

class OwnerFeedback extends StatelessWidget {
  const OwnerFeedback(this.api, {super.key});
  final Api api;
  Future<void> reply(BuildContext c, OwnerSectionState page, Json item) async {
    final values = await ownerForm(c, 'Reply to ${item['reader']}', [
      OwnerField('body', c.words.adminReply, multiline: true),
      if (item['bookId'] != null)
        OwnerField(
          'chapter',
          c.words.clientWaitUntilChapter,
          optional: true,
          hint: 'Leave blank to send immediately.',
        ),
    ], ok: c.words.adminSendReply);
    if (!c.mounted || values == null) return;
    final wait = values['chapter'] ?? '';
    final chapter = int.tryParse(wait);
    if (wait.isNotEmpty && (chapter == null || chapter <= 0)) {
      toast(c, c.words.clientEnterAChapterNumberAboveZero);
      return;
    }
    await page.send(
      Operation.postAdminFeedbackIdReply,
      id: item['id'] as String?,
      body: {'body': values['body'], 'upToChapter': ?chapter},
    );
  }

  @override
  Widget build(BuildContext context) =>
      OwnerSection(api, Operation.adminFeedback, (c, value, page) {
        final all = items(value, 'items');
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (all.isEmpty) Text(context.words.clientNoFeedbackYet),
            for (final item in all)
              panel([
                text('${item['reader']} · ${item['state']}', 17, bold: true),
                if (item['kind'] != null ||
                    item['bookTitle'] != null ||
                    item['createdAt'] != null)
                  Text(
                    [
                      item['kind'],
                      item['bookTitle'],
                      if (item['createdAt'] != null)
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
                        ? context.words.clientYourReply
                        : 'Held until chapter ${item['replyUpTo']}',
                  ),
                  Text(item['reply'] as String),
                ],
                gap(10),
                actions([
                  TextButton(
                    onPressed: () => reply(c, page, item),
                    child: Text(
                      item['reply'] == null
                          ? context.words.adminReply
                          : context.words.adminReplyAgain,
                    ),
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
      });
}
