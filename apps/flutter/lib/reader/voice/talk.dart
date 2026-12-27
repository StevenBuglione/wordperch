import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_agents.dart';
import '../../data/voice_receipts.dart';
import '../../domain/text_anchor.dart';
import '../artwork.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../composer/switch.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../place_store.dart';
import '../reading_session.dart';
import 'agent_choices.dart';
import 'conversation.dart';
import 'deeds.dart';
import 'panel.dart';
import 'phone_talk.dart';
import 'reader_hands.dart';
import 'scope.dart';
import 'status.dart';

export 'scope.dart' show VoiceScope;

Future<VoiceDesk?> openVoices(LibrarySession session) async {
  if (session.offline || session.api.isDisplay || !session.reader.canAsk) {
    return null;
  }
  return VoiceDesk.open(session.api, session.reader.id);
}

Future<VoiceDesk?> voiceDesk(LibrarySession session) async {
  try {
    final desk = await openVoices(session);
    return desk != null && desk.offer.offered ? desk : null;
  } on Object catch (_) {
    return null;
  }
}

Future<void> talkHere(
  BuildContext context,
  LibrarySession session,
  ReadingSession reader,
  CatalogBook book,
  VoiceDesk desk, {
  required Places places,
  required VoidCallback contents,
  ReadRange? selection,
}) async {
  assert(!newChatOn(context), 'Phones open the new chat and live voice');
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
  final deeds = VoiceDeeds(
    SessionHands(reader, places, (href: href, offset: offset)),
    VoiceReceipts(session.api),
    until: selected?.end,
    contents: contents,
  );
  final talk = _Talk(
    deeds: deeds,
    session: session,
    book: book,
    desk: desk,
    heading: [book.title, ?chapterLine(context.words, reader)].join(' · '),
    at: (bookId: book.id, href: href, offset: offset),
    actions: {'bookmark': () => places.keep(href, offset, words)},
  );
  final first = desk.offer.current;
  var asks = first == null || first.allowed == false;
  while (true) {
    if (asks && !await chooseAgent(context, session, desk)) return;
    final agent = desk.offer.current;
    if (agent == null || !context.mounted) return;
    final again = await talk.hold(context, agent);
    if (!context.mounted) return;
    if (!again) return afterTalk(context, deeds);
    asks = true;
  }
}

Future<void> afterTalk(BuildContext context, VoiceDeeds deeds) async {
  if (deeds.readsOn) {
    deeds.readsOn = false;
    await deeds.hands.play();
  }
  await deeds.settled;
  if (!context.mounted) return;
  final w = context.words;
  final deed = deeds.latest;
  final offer = switch (deed) {
    VoiceDeed(undoable: true) => (label: w.voiceUndo, tap: deeds.undo),
    VoiceDeed(state: DeedState.unknown) => (
      label: w.voiceCheck,
      tap: deeds.checkAgain,
    ),
    _ when deeds.wayBack != null => (label: w.voiceBackHere, tap: deeds.goBack),
    _ => null,
  };
  if (offer == null) return;
  final line = deed?.said(w) ?? '';
  toast(
    context,
    line.isEmpty ? w.voiceMoved : line,
    action: (
      label: offer.label,
      tap: () async {
        await offer.tap();
        if (context.mounted) await afterTalk(context, deeds);
      },
    ),
  );
}

class _Talk {
  const _Talk({
    required this.deeds,
    required this.session,
    required this.book,
    required this.desk,
    required this.heading,
    required this.at,
    required this.actions,
  });
  final VoiceDeeds deeds;
  final LibrarySession session;
  final CatalogBook book;
  final VoiceDesk desk;
  final String heading;
  final Passage at;
  final VoiceActions actions;

  Future<bool> hold(BuildContext context, VoiceAgentInfo agent) async {
    final factory = context.getInheritedWidgetOfExactType<VoiceScope>();
    final audio = voiceAudio(context);
    final talk =
        factory?.create(agent, deeds, audio) ??
        Conversation(
          session.api.openReaderVoice,
          audio,
          agent,
          language: Localizations.localeOf(context).toLanguageTag(),
          actions: actions,
          deeds: deeds,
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
          ),
        );
      } else {
        await showPanel<void>(
          context,
          TalkPanel(talk, heading, options: options),
        );
      }
      if (!again) await talk.hangUp();
    } finally {
      talk.dispose();
    }
    return again;
  }
}
