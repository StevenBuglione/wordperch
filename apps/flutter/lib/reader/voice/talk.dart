import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../domain/text_anchor.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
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
  final Conversation Function(String) create;
  @override
  bool updateShouldNotify(VoiceScope old) =>
      old.create != create || old.bookAction != bookAction;
}

Future<String?> voiceAccount(LibrarySession session) async {
  if (session.offline || session.api.isDisplay || !session.reader.canAsk) {
    return null;
  }
  try {
    final result = await session.api.get(
      Operation.getVoiceAvailability,
      reader: session.reader.id,
    );
    if (result['available'] == true && result['account'] is String) {
      return result['account'] as String;
    }
  } on Object catch (_) {}
  return null;
}

Future<void> talkHere(
  BuildContext context,
  LibrarySession session,
  ReadingSession reader,
  CatalogBook book,
  String account, {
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
  final heading =
      '${book.title} · ${context.words.notesChapter(reader.section + 1)}';
  final factory = context.getInheritedWidgetOfExactType<VoiceScope>();
  final talk =
      factory?.create(account) ??
      Conversation(session.api.openReaderVoice, DeviceAudio(), account);
  try {
    unawaited(talk.start((bookId: book.id, href: reader.href, offset: offset)));
    final display = displayOf(context);
    if (display.readerChrome) {
      await showPhoneTalk(
        context,
        session,
        book,
        TalkPanel(
          talk,
          heading,
          jacket: BookCover(session, book, 50),
          excerpt: display.mobile && !display.short
              ? selected != null
                    ? reader.text.substring(selected.start, selected.end)
                    : voiceExcerpt(
                        reader.text,
                        visible,
                        firstBody: reader.markup?.firstBody ?? 0,
                      )
              : null,
        ),
      );
    } else {
      await showPanel<void>(context, TalkPanel(talk, heading));
    }
  } finally {
    talk.dispose();
  }
}
