import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_agents.dart';
import '../../domain/text_anchor.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../place_store.dart';
import '../reading_session.dart';
import 'agents.dart';
import 'conversation.dart';
import 'native_audio.dart' if (dart.library.js_interop) 'browser_audio.dart';
import 'panel.dart';
import 'phone_talk.dart';

class VoiceScope extends InheritedWidget {
  const VoiceScope(
    this.create, {
    super.key,
    required super.child,
    this.bookAction,
  });
  final VoidCallback? Function(BuildContext, LibrarySession, CatalogBook)?
  bookAction;
  final Conversation Function(VoiceAgentInfo) create;
  @override
  bool updateShouldNotify(VoiceScope old) =>
      old.create != create || old.bookAction != bookAction;
}

Future<VoiceDesk?> voiceDesk(LibrarySession session) async {
  if (session.offline || session.api.isDisplay || !session.reader.canAsk) {
    return null;
  }
  return VoiceDesk.open(session.api, session.reader.id);
}

Future<void> talkHere(
  BuildContext context,
  LibrarySession session,
  ReadingSession reader,
  CatalogBook book,
  VoiceDesk desk, {
  required Places places,
  ReadRange? selection,
}) async {
  if (reader.text.isEmpty ||
      displayOf(context).couch ||
      session.api.isDisplay ||
      session.offline ||
      !session.reader.canAsk) {
    return;
  }
  final visible = reader.visiblePage;
  final selected = selection == null
      ? null
      : selectedWords(reader.text, selection);
  if (selection != null && selected == null) return;
  final offset = (selected?.start ?? visible?.start ?? reader.offset).clamp(
    0,
    reader.text.length - 1,
  );
  if (reader.text.substring(offset).trim().isEmpty) return;
  reader.stopVoice?.call();
  reader.pause();
  final (href, words) = (reader.href, reader.text);
  final talk = _Talk(
    session: session,
    book: book,
    desk: desk,
    heading:
        '${book.title} · ${context.words.notesChapter(reader.section + 1)}',
    at: (bookId: book.id, href: href, offset: offset),
    excerpt: selected != null
        ? words.substring(selected.start, selected.end)
        : voiceExcerpt(
            words,
            visible,
            firstBody: reader.markup?.firstBody ?? 0,
          ),
    actions: {'bookmark': () => places.keep(href, offset, words)},
  );
  var asks = desk.offer.current?.allowed == false;
  while (true) {
    if (asks && !await chooseAgent(context, desk)) return;
    final agent = desk.offer.current;
    if (agent == null || !context.mounted) return;
    if (!await talk.hold(context, agent) || !context.mounted) return;
    asks = true;
  }
}

class _Talk {
  const _Talk({
    required this.session,
    required this.book,
    required this.desk,
    required this.heading,
    required this.at,
    required this.excerpt,
    required this.actions,
  });
  final LibrarySession session;
  final CatalogBook book;
  final VoiceDesk desk;
  final String heading;
  final Passage at;
  final String? excerpt;
  final VoiceActions actions;

  Future<bool> hold(BuildContext context, VoiceAgentInfo agent) async {
    final factory = context.getInheritedWidgetOfExactType<VoiceScope>();
    final talk =
        factory?.create(agent) ??
        Conversation(
          session.api.openReaderVoice,
          DeviceAudio(),
          agent,
          language: Localizations.localeOf(context).toLanguageTag(),
          actions: actions,
        );
    var again = false;
    final options = desk.offer.choice ? () => again = true : null;
    try {
      unawaited(talk.start(at));
      final display = displayOf(context);
      if (display.readerChrome) {
        await showPhoneTalk(
          context,
          session,
          book,
          TalkPanel(
            talk,
            heading,
            options: options,
            jacket: BookCover(session, book, 50),
            excerpt: display.mobile && !display.short ? excerpt : null,
          ),
        );
      } else {
        await showPanel<void>(
          context,
          TalkPanel(talk, heading, options: options),
        );
      }
    } finally {
      talk.dispose();
    }
    return again;
  }
}
