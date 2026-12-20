import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/book_privacy.dart';
import '../data/catalog.dart';
import '../data/remote.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'collections/membership.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'inbox.dart';
import 'intelligence/book_privacy.dart';
import 'library_session.dart';
import 'loan_actions.dart';
import 'settings/heading.dart';

enum BookMenuResult { finish, returned }

class BookActions extends StatefulWidget {
  const BookActions(this.session, this.book, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  @override
  State<BookActions> createState() => _BookActions();
}

class _BookActions extends State<BookActions> {
  late Future<Json> request = fetch();
  bool busy = false;
  late final remote = RemoteControl(widget.session.api);
  late final devices = remote.live().catchError((Object _) => <RemoteNow>[]);
  Future<void> send(RemoteNow device) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await remote.command(device.id, 'open:${widget.book.id}');
      if (mounted) Navigator.pop(context, device);
    } on Object catch (e) {
      if (mounted) {
        setState(() => busy = false);
        toast(
          context,
          e is ApiFailure && e.code == 'display_not_on'
              ? '${device.name} is off.'
              : humanError(e),
        );
      }
    }
  }

  Future<Json> fetch() => widget.session.browse.marks(widget.book.id);
  Future<void> change(Future<void> Function() task) async {
    if (!mounted || busy) return;
    setState(() => busy = true);
    try {
      await task();
      widget.session.refresh();
      if (mounted) Navigator.pop(context);
    } on Object catch (e) {
      if (mounted) {
        setState(() => busy = false);
        toast(context, humanError(e));
      }
    }
  }

  @override
  Widget build(BuildContext context) => Pending(
    request,
    (marks) {
      void save(String field, Object value) => change(() async {
        await widget.session.browse.change(widget.book.id, field, value);
      });
      Widget toggle(String key, IconData icon, String add, String remove) {
        final active = marks[key] == true;
        return ListTile(
          leading: WpGlyph(icon),
          title: Text(active ? remove : add),
          onTap: busy
              ? null
              : () => key == 'finished' && !active
                    ? Navigator.pop(context, BookMenuResult.finish)
                    : save(key, !active),
        );
      }

      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(
            widget.book.title,
            22,
            bold: true,
            lines: 2,
            align: TextAlign.center,
          ),
          gap(14),
          Wrap(
            spacing: 7,
            children: [
              for (final entry in const {
                'loved': 'Loved it',
                'liked': 'Liked it',
                'not': 'Not for me',
              }.entries)
                ChoiceChip(
                  label: Text(entry.value),
                  selected: marks['rating'] == entry.key,
                  onSelected: busy
                      ? null
                      : (v) => save('rating', v ? entry.key : ''),
                ),
            ],
          ),
          if (busy) const LinearProgressIndicator(),
          if (!widget.session.api.isDisplay)
            FutureBuilder(
              future: devices,
              builder: (context, snapshot) => Column(
                children: [
                  for (final device in snapshot.data ?? const <RemoteNow>[])
                    ListTile(
                      leading: const WpGlyph(Icons.tv),
                      title: Text('Read on ${device.name}'),
                      onTap: busy ? null : () => send(device),
                    ),
                ],
              ),
            ),
          gap(12),
          if (!widget.session.api.isDisplay)
            for (final lists in [false, true])
              ListTile(
                leading: WpGlyph(
                  lists
                      ? Icons.playlist_add_check
                      : Icons.collections_bookmark_outlined,
                ),
                title: Text(
                  lists
                      ? context.words.libraryMenuAddToList
                      : context.words.libraryMenuAddToCollection,
                ),
                onTap: busy
                    ? null
                    : () => showPage<void>(
                        context,
                        Membership(
                          widget.session,
                          widget.book.id,
                          lists: lists,
                        ),
                      ),
              ),
          toggle(
            'next',
            Icons.playlist_add,
            'Read next',
            'Remove from Read next',
          ),
          toggle(
            'finished',
            Icons.check_circle_outline,
            'Mark as finished',
            'Mark as unfinished',
          ),
          if (!widget.session.api.isDisplay)
            LoanActions(
              widget.session,
              widget.book,
              onReturned: () {
                if (mounted) Navigator.pop(context, BookMenuResult.returned);
              },
            ),
          toggle(
            'hidden',
            Icons.visibility_off_outlined,
            'Hide from Home',
            'Show on Home',
          ),
          if (widget.session.reader.canAsk && !widget.session.api.isDisplay)
            BookPrivacySwitch(
              BookPrivacy(
                widget.session.api,
                widget.session.reader.id,
                widget.book.id,
              ),
              key: ValueKey(widget.book.id),
            ),
          ListTile(
            leading: const Icon(Icons.restart_alt),
            title: Text(context.words.libraryMenuStartOver),
            onTap: busy
                ? null
                : () async {
                    if (await confirmChange(
                      context,
                      context.words.libraryMenuStartOverTitle,
                      context
                          .words
                          .clientThisClearsYourSavedPositionAndFinished,
                      context.words.libraryMenuStartOver,
                    )) {
                      await change(
                        () => widget.session.browse.reset(widget.book.id),
                      );
                    }
                  },
          ),
          ListTile(
            leading: const Icon(Icons.outlined_flag),
            title: Text(context.words.clientReportABookIssue),
            onTap: busy
                ? null
                : () => openPreference<void>(
                    context,
                    FeedbackPage(widget.session.account, book: widget.book.id),
                  ),
          ),
        ],
      );
    },
    retry: () => setState(() {
      request = fetch();
    }),
  );
}
