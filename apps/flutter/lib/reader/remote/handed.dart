import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../data/notes.dart';
import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../annotation_editor.dart';
import '../collections/membership.dart';
import '../components.dart';
import '../composer/hub.dart';
import '../guest/hand_panel.dart' show handNamed;
import '../i18n/language.dart';
import '../inbox.dart';
import '../library_session.dart';
import '../notebook/doors.dart';
import '../notebook/page/view.dart';
import '../notes/writing.dart';
import '../settings/heading.dart';

IconData handMark(String kind) => switch (kind) {
  'draft' => Icons.edit_note,
  'note' => Icons.edit_outlined,
  'chat' => Icons.chat_bubble_outline_rounded,
  'list' => Icons.playlist_add_check,
  'source' => Icons.language,
  _ => Icons.outlined_flag,
};

Future<void> openHanded(
  BuildContext context,
  LibrarySession session,
  RemoteNow tv,
  NotesDoors doors,
) async {
  final handed = tv.handoff;
  if (handed == null) return;
  final opened = await _opener(context, session, handed, doors);
  if (opened == null || !context.mounted) return;
  session.tvOffer.decline(handed.id);
  unawaited(
    RemoteControl(session.api)
        .command(tv.id, 'took:${handed.id}')
        .then<void>((_) {}, onError: (Object _) {}),
  );
  await opened(context);
}

typedef _Open = Future<void> Function(BuildContext context);

Future<_Open?> _opener(
  BuildContext context,
  LibrarySession session,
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
        final thread = handed.target;
        final book = thread == null && handed.book != null
            ? CatalogBook.fromJson(
                (await session.catalog.details(handed.book!))['book'] as Json,
              )
            : null;
        return (BuildContext context) => showPage<void>(
          context,
          ChatRoute(session, thread: thread, book: book),
          location: ReaderLocation(
            thread == null ? ['ask', ?book?.id] : ['chats', thread],
            'Chats',
          ),
        );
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
  const HandedCard(this.session, this.tv, {super.key});
  final LibrarySession session;
  final RemoteNow tv;

  @override
  Widget build(BuildContext context) {
    final handed = tv.handoff;
    if (handed == null) return const SizedBox.shrink();
    final w = context.words, tones = Tones.of(context);
    final name = handNamed(w, handed.kind);
    final from = [
      if (handed.title?.trim() case final title? when title.isNotEmpty) title,
      w.withTvFrom(tv.name),
    ].join(' · ');
    return GlassSurface(
      radius: UiCorner.group,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 64),
        child: Row(
          children: [
            Expanded(
              child: Press(
                '$name. $from',
                () {
                  Haptics.open();
                  session.takeHanded?.call(tv);
                },
                Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(16, 10, 8, 10),
                  child: Row(
                    spacing: 14,
                    children: [
                      WpGlyph(
                        handMark(handed.kind),
                        size: 26,
                        color: tones.ink,
                      ),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              name,
                              maxLines: 2,
                              style: type(
                                17,
                                weight: FontWeight.w600,
                                color: tones.ink,
                              ),
                            ),
                            Text(
                              from,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: type(15, color: tones.secondary),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
                grow: false,
                radius: UiCorner.group,
              ),
            ),
            Press(
              w.withTvNotNow,
              () => session.tvOffer.decline(handed.id),
              SizedBox.square(
                dimension: 52,
                child: Center(
                  child: WpGlyph(Icons.close, size: 18, color: tones.secondary),
                ),
              ),
              feel: true,
            ),
          ],
        ),
      ),
    );
  }
}
