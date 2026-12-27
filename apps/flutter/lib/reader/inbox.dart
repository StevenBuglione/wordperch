import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/discovery.dart';
import '../data/helpers.dart' show HelperEdit;
import '../data/reader_account.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'admin/common.dart' show dateAt;
import 'components.dart';
import 'devices/sign_in_notice.dart';
import 'helpers/page.dart';
import 'helpers/parts.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'settings/phone_feedback.dart';
import 'settings/phone_inbox.dart';
import 'shelves.dart';

Future<void> fromAccount(
  BuildContext context,
  LibrarySession session,
  String id,
  BookAction open,
) async {
  try {
    final details = Details.fromJson(await session.catalog.details(id));
    if (context.mounted && ModalRoute.of(context)?.isCurrent == true) {
      open(details.book);
    }
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}

class Inbox extends StatelessWidget {
  const Inbox(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;
  @override
  Widget build(BuildContext context) {
    final account = session.account;
    return AccountPanel<List<News>>.list(
      context.words.appTabInbox,
      () async {
        final items = await account.inbox();
        await session.alerts.raise(items);
        return items;
      },
      (c, entries, update, refresh) {
        Future<void> markRead() => update(() async {
          await account.seen();
          return account.inbox();
        });
        void helper(String id) =>
            unawaited(pushHelper<void>(c, HelperPage(session, id, open)));
        Future<bool> pause(News item) async {
          try {
            await session.helpers.change(
              item.helper!,
              const HelperEdit(on: false),
            );
            return true;
          } on Object catch (error) {
            if (c.mounted) toast(c, helperProblem(c, error));
            return false;
          }
        }

        if (displayOf(c).mobile) {
          return PhoneInbox(
            entries,
            markRead,
            refresh,
            (id) => fromAccount(c, session, id, open),
            (item) async {
              await answerSecurityNotice(c, session, item);
              await refresh?.call();
            },
            helper: helper,
            pause: pause,
          );
        }
        if (entries.isEmpty) return Notice(context.words.clientYouReCaughtUp);
        return ListView.builder(
          padding: const EdgeInsets.all(18),
          itemCount: entries.length + 1,
          itemBuilder: (c, i) {
            if (i == 0) {
              return entries.any((v) => v.unread)
                  ? Align(
                      alignment: Alignment.centerRight,
                      child: TextButton(
                        onPressed: markRead,
                        child: Text(context.words.clientMarkAllAsRead),
                      ),
                    )
                  : const SizedBox.shrink();
            }
            final row = entries[i - 1], id = row.book;
            return ListTile(
              contentPadding: const EdgeInsets.symmetric(
                vertical: 8,
                horizontal: 6,
              ),
              leading: row.unread
                  ? WpGlyph(
                      Icons.circle,
                      size: 10,
                      color: Tones.of(context).accent,
                      semanticLabel: context.words.libraryVolumeUnread,
                    )
                  : const SizedBox(width: 10),
              title: Text(row.title),
              subtitle: Text(
                row.security ? '${row.body}\n${dateAt(c, row.at)}' : row.body,
              ),
              trailing: id != null || row.helper != null
                  ? const WpGlyph(Icons.chevron_right)
                  : null,
              onTap: row.security
                  ? () => answerSecurityNotice(c, session, row)
                  : row.helper != null
                  ? () => helper(row.helper!)
                  : id == null
                  ? null
                  : () => fromAccount(c, session, id, open),
            );
          },
        );
      },
    );
  }
}

class FeedbackPage extends StatefulWidget {
  const FeedbackPage(this.account, {this.book, super.key});
  final ReaderAccount account;
  final String? book;
  @override
  State<FeedbackPage> createState() => _FeedbackPage();
}

class _FeedbackPage extends State<FeedbackPage> {
  final input = TextEditingController();
  bool sending = false;
  String kind = 'idea';
  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  Future<void> send() async {
    if (sending || input.text.trim().isEmpty) return;
    setState(() => sending = true);
    try {
      await holdPage(
        context,
        () => widget.account.send(
          widget.book != null ? 'book' : kind,
          input.text,
          book: widget.book,
        ),
      );
      if (mounted) {
        toast(context, context.words.clientSentToYourAdministrator);
        leavePage(context);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => sending = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (displayOf(context).mobile) {
      return ValueListenableBuilder(
        valueListenable: input,
        builder: (context, value, child) => PhoneFeedback(
          report: widget.book != null,
          sending: sending,
          input: input,
          kind: kind,
          choose: (value) {
            if (!sending) setState(() => kind = value);
          },
          send: send,
        ),
      );
    }
    return Subpage(
      context.words.clientContactAdministrator,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 640),
          child: ListView(
            padding: const EdgeInsets.all(18),
            children: [
              if (widget.book == null)
                SegmentedButton<String>(
                  segments: [
                    ButtonSegment(
                      value: 'idea',
                      label: Text(context.words.studyFieldNameIdea),
                    ),
                    ButtonSegment(
                      value: 'problem',
                      label: Text(context.words.adminFeedbackProblem),
                    ),
                  ],
                  selected: {kind},
                  onSelectionChanged: sending
                      ? null
                      : (v) => setState(() => kind = v.single),
                ),
              gap(18),
              TextField(
                controller: input,
                enabled: !sending,
                minLines: 5,
                maxLines: 10,
                maxLength: 4000,
                onChanged: (_) => setState(() {}),
                decoration: InputDecoration(
                  labelText: context.words.adminColumnMessage,
                  alignLabelWithHint: true,
                  border: const OutlineInputBorder(),
                ),
              ),
              text(
                widget.book == null
                    ? context.words.clientMessageNotice
                    : context.words.libraryAdminSeesBook,
                15,
                color: muted,
              ),
              gap(18),
              FilledButton(
                onPressed: sending || input.text.trim().isEmpty ? null : send,
                child: Text(
                  sending
                      ? context.words.clientSending
                      : context.words.settingsSend,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
