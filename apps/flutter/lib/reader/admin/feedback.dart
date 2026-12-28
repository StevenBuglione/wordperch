import 'package:material_ui/material_ui.dart';

import '../../ui/glass_menu.dart';
import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import 'common.dart';

class OwnerFeedback extends StatelessWidget {
  const OwnerFeedback(this.api, {super.key});
  final Api api;
  Future<void> reply(BuildContext c, OwnerSectionState page, Json item) async {
    final values =
        await ownerForm(c, (w) => w.adminFeedbackReplyTo(item['reader']), [
          OwnerField('body', (w) => w.adminReply, multiline: true),
          if (item['bookId'] != null)
            OwnerField(
              'chapter',
              (w) => w.clientWaitUntilChapter,
              optional: true,
              hint: (w) => w.adminFeedbackSendNow,
            ),
        ], ok: (w) => w.adminSendReply);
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
            if (all.isEmpty) empty(context.words.clientNoFeedbackYet),
            for (final item in all)
              panel([
                text(item['reader'] as String, 17, bold: true),
                Text(
                  [
                    switch (item['state']) {
                      'new' => context.words.adminFeedbackNew,
                      'done' => context.words.adminFeedbackDone,
                      _ => context.words.adminFeedbackRead,
                    },
                    feedbackKind(context.words, item['kind'] as String?),
                    item['bookTitle'],
                    if (item['createdAt'] != null)
                      dateAt(context, item['createdAt'] as int?),
                  ].nonNulls.join(' · '),
                ),
                gap(16),
                ReadableText(item['body'] as String),
                if (item['diagnostics'] != null)
                  ReadableText(item['diagnostics'] as String),
                if (item['reply'] != null) ...[
                  gap(12),
                  Text(
                    item['replyUpTo'] == null
                        ? context.words.clientYourReply
                        : context.words.adminFeedbackHeld(item['replyUpTo']),
                  ),
                  Text(item['reply'] as String),
                ],
                gap(10),
                _FeedbackActions(item, page, () => reply(c, page, item)),
              ]),
          ],
        );
      });
}

class _FeedbackActions extends StatelessWidget {
  const _FeedbackActions(this.item, this.page, this.reply);
  final Json item;
  final OwnerSectionState page;
  final VoidCallback reply;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final options = {
      if (item['state'] == 'new') 'read': w.adminFeedbackMarkRead,
      if (item['state'] == 'done')
        'new': w.adminFeedbackReopen
      else
        'done': w.adminFeedbackMarkDone,
    };
    Future<void> mark(String state) async {
      await page.send(
        Operation.adminMarkFeedback,
        id: item['id'] as String?,
        body: {'state': state},
      );
    }

    final label = item['reply'] == null ? w.adminReply : w.adminReplyAgain;
    if (!displayOf(context).readerChrome) {
      return actions([
        TextButton(onPressed: reply, child: Text(label)),
        for (final option in options.entries)
          TextButton(
            onPressed: () => mark(option.key),
            child: Text(option.value),
          ),
      ]);
    }
    return Row(
      children: [
        Expanded(
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: TextButton(onPressed: reply, child: Text(label)),
          ),
        ),
        Builder(
          builder: (anchor) =>
              circle(w.adminColumnStatus, Icons.more_horiz, () async {
                final result = await showGlassMenu<String>(
                  anchor,
                  dismiss: w.commonClose,
                  width: 248,
                  items: [
                    for (final option in options.entries)
                      GlassMenuItem(
                        option.key,
                        option.value,
                        option.key == 'new'
                            ? Icons.undo
                            : option.key == 'read'
                            ? Icons.drafts_outlined
                            : Icons.check_circle_outline,
                      ),
                  ],
                );
                if (result != null && anchor.mounted) await mark(result);
              }, menu: true),
        ),
      ],
    );
  }
}

String? feedbackKind(ReaderStrings w, String? kind) => switch (kind) {
  'idea' => w.adminFeedbackIdea,
  'problem' => w.adminFeedbackProblem,
  'book' => w.adminFeedbackBook,
  _ => kind,
};
