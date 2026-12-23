import 'dart:async';
import 'dart:js_interop';

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import 'data/device_storage.dart';
import 'data/reading_settings.dart';
import 'domain/chat_attachment.dart';
import 'reader/application.dart';
import 'reader/composer/desk.dart';
import 'reader/composer/page.dart';
import 'reader/composer/panels.dart';
import 'reader/device_style.dart';
import 'reader/voice/talk.dart';
import 'speech/speaker.dart';
import 'speech/speech_input.dart';
import 'studio/chat_preview/frame.dart';
import 'studio/chat_preview/server.dart';
import 'studio/chat_preview/speech.dart';
import 'studio/library.dart';
import 'studio/sample_chapter.dart';
import 'studio/speech.dart';
import 'studio/voice.dart';

@JS('wpPreview')
external set _drive(JSFunction command);

Future<void> main() => runZoned(
  _start,
  zoneValues: {Speaker: SampleNarrator.new, SpeechInput: PreviewSpeech.new},
);

Future<void> _start() async {
  final query = Uri.base.queryParameters;
  final storage = DeviceStorage({
    'welcomed': '1',
    'ui.language': 'en',
    if (query['theme'] == 'paper') 'mode': 'PAPER',
  });
  await storage.isolate(() async {
    WidgetsFlutterBinding.ensureInitialized();
    final style = DeviceStyle(await ReadingSettings.open(null));
    final library = StudioLibrary('standard');
    final server = ChatPreviewState();
    final look = PreviewLook(
      width: double.tryParse(query['w'] ?? '') ?? 402,
      height: double.tryParse(query['h'] ?? '') ?? 874,
      scale: double.tryParse(query['scale'] ?? '') ?? 1,
      still: query['motion'] == 'reduced',
    );
    final app = GlobalKey();
    final api = library.open(
      tv: false,
      wrap: (inner) => ChatPreviewClient(inner, server, library.books),
    );
    final steps = PreviewSteps(app, server, style, look);
    runApp(
      PreviewFrame(
        look: look,
        bare: query.containsKey('frame'),
        paper: () => style.settings.appearance == Appearance.paper,
        steps: steps.all,
        child: ListenableBuilder(
          listenable: style,
          child: ChatFiles(
            pick: previewFile,
            child: VoiceScope(
              sampleConversation,
              audio: SampleAudio.new,
              child: ReaderApplication(
                api,
                key: app,
                style: style,
                startPath: const ['ask'],
                navigate: (_) {},
              ),
            ),
          ),
          builder: (_, child) => child!,
        ),
      ),
    );
    await steps.settled();
    if (query['state'] case final String name) await steps.show(name);
    final show = Zone.current.bindUnaryCallback<Future<void>, String>(
      steps.show,
    );
    _drive = ((JSString name) => show(name.toDart).toJS).toJS;
  });
}

Future<ChatAttachment?> previewFile({required bool photo}) async =>
    ChatAttachment(
      kind: photo ? AttachmentKind.photo : AttachmentKind.file,
      title: photo ? 'Photo' : 'Reading list.pdf',
    );

class PreviewSteps {
  PreviewSteps(this.root, this.server, this.style, this.look);
  final GlobalKey root;
  final ChatPreviewState server;
  final DeviceStyle style;
  final PreviewLook look;

  static const names = {
    'new': 'New chat',
    'conversation': 'A conversation',
    'answering': 'Answering',
    'context': 'With a passage',
    'next': 'Next question waiting',
    'unsent': 'Not sent',
    'offline': 'Offline',
    'unconnected': 'No AI account',
  };

  List<PreviewStep> get all => [
    for (final entry in names.entries)
      (title: entry.value, run: () => unawaited(show(entry.key))),
    (
      title: 'Light or dark',
      run: () => style.change(
        (s) => s.chooseAppearance(
          s.appearance == Appearance.paper ? Appearance.dark : Appearance.paper,
        ),
      ),
    ),
    (
      title: 'Text size',
      run: () => look.change(
        scale: look.scale == 1
            ? 1.35
            : look.scale < 1.5
            ? 2
            : 1,
      ),
    ),
    (
      title: 'Smaller phone',
      run: () => look.change(
        width: look.width == 402 ? 360 : 402,
        height: look.width == 402 ? 800 : 874,
      ),
    ),
    (title: 'Reduced motion', run: () => look.change(still: !look.still)),
  ];

  ChatDesk? get desk {
    ChatDesk? found;
    void visit(Element element) {
      if (element.widget case final ChatPage page) found = page.desk;
      if (found == null) element.visitChildren(visit);
    }

    root.currentContext?.visitChildElements(visit);
    return found;
  }

  Future<void> settled() async {
    for (var i = 0; i < 100; i++) {
      final ready = desk;
      if (ready != null && ready.chat.models != null && ready.book != null) {
        return;
      }
      await Future<void>.delayed(const Duration(milliseconds: 50));
    }
  }

  Future<void> show(String name) async {
    if (name.startsWith('pace')) {
      timeDilation = double.parse(name.substring(4));
      return;
    }
    final chat = desk;
    if (chat == null) return;
    if (chat.chat.responding) await chat.chat.stop();
    chat.focus.unfocus();
    if (server.offline || !server.connected) {
      server.change(offline: false, connected: true);
      chat.reachable = true;
      await chat.chat.refreshModels();
    }
    chat.clear();
    switch (name) {
      case 'conversation':
        await chat.open('crossing');
      case 'answering':
        chat.fresh();
        await chat.send(words: 'Why does the old map matter?');
      case 'context':
        chat
          ..fresh()
          ..attach(ChatAttachment.quote(riverLine, book: 'test', chapter: 1))
          ..focus.requestFocus();
      case 'next':
        chat.fresh();
        await chat.send(words: 'Why does the old map matter?');
        await chat.send(words: 'And who made the second one?');
      case 'unsent':
        await chat.open('crossing');
        server.change(fails: true);
        await chat.send(words: 'Did Jory know about the door?');
      case 'offline':
        await chat.open('crossing');
        server.change(offline: true);
        chat.write('Did Jory know about the door?');
        chat.reachable = false;
      case 'unconnected':
        chat.fresh();
        server.change(connected: false);
        await chat.chat.refreshModels();
      default:
        chat.fresh();
    }
  }
}
