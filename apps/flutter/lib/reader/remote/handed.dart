import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/notes.dart';
import '../../data/remote.dart';
import '../annotation_editor.dart';
import '../collections/membership.dart';
import '../components.dart';
import '../guest/hand_panel.dart' show handNamed;
import '../i18n/language.dart';
import '../inbox.dart';
import '../library_session.dart';
import '../notebook/doors.dart';
import '../notebook/page/view.dart';
import '../notes/writing.dart';
import '../remote_screen.dart';
import '../settings/heading.dart';
import 'offer_card.dart';

IconData handMark(String kind) => switch (kind) {
  'draft' => Icons.edit_note,
  'note' => Icons.edit_outlined,
  'chat' => Icons.chat_bubble_outline_rounded,
  'list' => Icons.playlist_add_check,
  'source' => Icons.language,
  _ => Icons.outlined_flag,
};

String handedNamed(ReaderStrings w, String kind) =>
    kind == 'chat' ? w.withTvTalkHere : handNamed(w, kind);

Future<void> openHanded(
  BuildContext context,
  LibrarySession session,
  RemoteNow tv,
  NotesDoors doors,
) async {
  final handed = tv.handoff;
  if (handed == null) return;
  final opened = await _opener(context, session, tv, handed, doors);
  if (opened == null || !context.mounted) return;
  tookHanded(session, tv.id, handed.id);
  await opened(context);
}

void tookHanded(LibrarySession session, String tv, String handed) {
  session.tvOffer.decline(handed);
  unawaited(
    RemoteControl(
      session.api,
    ).command(tv, 'took:$handed').then<void>((_) {}, onError: (Object _) {}),
  );
}

typedef _Open = Future<void> Function(BuildContext context);

Future<_Open?> _opener(
  BuildContext context,
  LibrarySession session,
  RemoteNow tv,
  RemoteHanded handed,
  NotesDoors doors,
) async {
  _Open? missing() {
    if (context.mounted) toast(context, context.words.withTvGone);
    return null;
  }

  try {
    switch (handed.kind) {
      case 'note':
        return (BuildContext context) =>
            openNotePage(context, doors, id: handed.target, book: handed.book);
      case 'draft':
        final drafts = await session.notebook.drafts();
        final found = drafts.where((d) => d['id'] == handed.target);
        if (found.isEmpty) return missing();
        final draft = Annotation.fromJson(found.first);
        return (BuildContext context) => showWriting(
          context,
          AnnotationEditor(session.notes, draft: draft),
          location: ReaderLocation(['finish-note', draft.id], 'Finish note'),
        );
      case 'chat':
        return (BuildContext context) async =>
            showRemote(context, session, tv.id, tv.name, ask: handed);
      case 'list':
        final book = handed.book;
        if (book == null) return missing();
        return (BuildContext context) =>
            showPage<void>(context, Membership(session, book, lists: true));
      case 'source':
        final link = Uri.tryParse(handed.link ?? '');
        if (link == null || !link.isScheme('https')) return missing();
        return (BuildContext _) =>
            launchUrl(link, mode: LaunchMode.externalApplication);
      case 'problem':
        return (BuildContext context) => openPreference<void>(
          context,
          FeedbackPage(session.account, book: handed.book),
        );
    }
    return missing();
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
    return null;
  }
}

class HandedCard extends StatelessWidget {
  const HandedCard(this.session, this.tv, {this.take, super.key});
  final LibrarySession session;
  final RemoteNow tv;
  final VoidCallback? take;

  @override
  Widget build(BuildContext context) {
    final handed = tv.handoff;
    if (handed == null) return const SizedBox.shrink();
    final w = context.words;
    return OfferCard(
      handMark(handed.kind),
      handedNamed(w, handed.kind),
      [
        if (handed.title?.trim() case final title? when title.isNotEmpty) title,
        w.withTvFrom(tv.name),
      ].join(' · '),
      () => take == null ? session.takeHanded?.call(tv) : take!(),
      () => session.tvOffer.decline(handed.id),
    );
  }
}
