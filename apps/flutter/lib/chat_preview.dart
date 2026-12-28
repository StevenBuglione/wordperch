import 'dart:async';
import 'dart:js_interop';

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import 'data/catalog.dart';
import 'data/device_storage.dart';
import 'data/reading_settings.dart';
import 'domain/chat_attachment.dart';
import 'domain/chat_projects.dart';
import 'reader/application.dart';
import 'reader/chats/page.dart';
import 'reader/chats/room_page.dart';
import 'reader/chats/rooms.dart';
import 'reader/chats/search.dart';
import 'reader/chats/stage.dart';
import 'reader/composer/desk.dart';
import 'reader/composer/dock.dart';
import 'reader/composer/extras.dart';
import 'reader/couch/talk.dart';
import 'reader/device_style.dart';
import 'reader/dock_scroll.dart';
import 'reader/listen_view.dart';
import 'reader/live/talk.dart';
import 'reader/reading_spot.dart';
import 'reader/thinking/lead.dart';
import 'reader/voice/live.dart';
import 'reader/voice/talk.dart';
import 'reader/workspace_control.dart';
import 'speech/speaker.dart';
import 'speech/speech_input.dart';
import 'studio/chat_preview/chats.dart';
import 'studio/chat_preview/frame.dart';
import 'studio/chat_preview/live.dart';
import 'studio/chat_preview/projects.dart';
import 'studio/chat_preview/server.dart';
import 'studio/chat_preview/speech.dart';
import 'studio/chat_preview/stage/books.dart';
import 'studio/chat_preview/stage/scripts.dart';
import 'studio/chat_preview/stage/voice.dart';
import 'studio/chat_preview/television.dart';
import 'studio/chat_preview/thinking/scripts.dart';
import 'studio/library.dart';
import 'studio/sample_chapter.dart';
import 'studio/speech.dart';
import 'ui/steady_semantics.dart';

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
    if (query['theme'] case final theme?) 'mode': theme.toUpperCase(),
  });
  await storage.isolate(() async {
    SteadyBinding.ensureInitialized();
    final style = DeviceStyle(await ReadingSettings.open(null));
    final owner = query['owner'] == 'on';
    final tv = query['view'] == 'tv';
    final screen = switch (query['view']) {
      'tv' => const Size(1920, 1080),
      'tablet' => const Size(1194, 834),
      'web' => const Size(1440, 900),
      _ => null,
    };
    final library = StudioLibrary('standard', antigravity: owner);
    final server = ChatPreviewState()
      ..change(slow: query['state'] == 'loading')
      ..lateCovers = query.containsKey('late')
      ..projects = true
      ..history =
          SampleHistory.values.asNameMap()[query['history']] ??
          SampleHistory.many;
    late final ChatPreviewClient client;
    final look = PreviewLook(
      width: double.tryParse(query['w'] ?? '') ?? screen?.width ?? 402,
      height: double.tryParse(query['h'] ?? '') ?? screen?.height ?? 874,
      scale: double.tryParse(query['scale'] ?? '') ?? 1,
      still: query['motion'] == 'reduced',
    );
    final app = GlobalKey();
    final api = library.open(
      tv: tv,
      wrap: (inner) => client = ChatPreviewClient(
        inner,
        server,
        library.books,
        cover: query['cover'],
      ),
    );
    if (owner) client.own();
    final talks = PreviewTalks(() => library.books);
    final steps = PreviewSteps(app, server, client, talks, style, look, tv: tv);
    final reader = ListenableBuilder(
      listenable: style,
      child: ChatExtras(
        pick: previewFile,
        thinking: ValueNotifier(ThinkingLevel.balanced),
        saveTalk: client.saveTalk,
        child: VoiceScope(
          (agent, deeds, audio) => switch (stageScripts[steps.script]) {
            final script? => steps.staged = StagedConversation(
              script,
              agent,
              canTouch: query['taps'] != 'none',
            ),
            _ => talks.create(agent, deeds, audio),
          },
          audio: talks.sound,
          child: ReaderApplication(
            api,
            key: app,
            style: style,
            startPath: [query['start'] ?? 'ask', if (tv) 'test'],
            navigate: (_) {},
          ),
        ),
      ),
      builder: (_, child) => child!,
    );
    runApp(
      screen != null
          ? PreviewScreen(look: look, child: reader)
          : PreviewFrame(
              look: look,
              bare: query.containsKey('frame'),
              style: style,
              paper: () => style.settings.appearance == Appearance.paper,
              steps: steps.all,
              child: reader,
            ),
    );
    if (!tv && !query.containsKey('start')) await steps.settled();
    if (query['state'] case final String name when name != 'loading') {
      await steps.show(name);
    }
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
  PreviewSteps(
    this.root,
    this.server,
    this.client,
    this.talks,
    this.style,
    this.look, {
    this.tv = false,
  });
  final bool tv;
  final ChatPreviewClient client;
  final PreviewTalks talks;
  final GlobalKey root;
  final ChatPreviewState server;
  final DeviceStyle style;
  final PreviewLook look;
  StagedConversation? staged;
  String? script;
  ReadingSpot? _spot;

  static const names = {
    'think-thinking': 'Thinking',
    'think-refused': 'Thinking, a chapter stays closed',
    'think-summary': 'Thinking, only a summary',
    'think-steps': 'Thinking, only steps',
    'think-stopped': 'Thinking, stopped',
    'think-failed': 'Thinking, then a problem',
    'think-card': 'Thinking, then words and a picture',
    'think-thinking:lead': 'Thinking, later in a chat',
    'think-voice': 'Thinking, by voice',
    'think-picture': 'Thinking, by voice with a picture',
    'chats': 'Chats',
    'return': 'Chats, with a draft',
    'begun': 'Chats, with an unsent new chat',
    'space': 'A book’s space',
    'known': 'What WordPerch remembers',
    'learned': 'Something new is remembered',
    'space-new': 'A book without chats',
    'space-later': 'A book, only later things kept',
    'space-loading': 'A book, slow connection',
    'space-offline': 'A book, offline',
    'space-failed': 'A book that won’t load',
    'space-off': 'A book with AI off',
    'search': 'Search chats',
    'one': 'One chat',
    'idle': 'Chats, no book being read',
    'heavy': 'One busy book',
    'heavy-loose': 'One busy book, last chat about none',
    'heavy-idle': 'One busy book, none being read',
    'heavy-gone': 'A busy book that left the library',
    'heavy-bare': 'A busy book without a picture',
    'long': 'A longer conversation',
    'loading': 'Slow connection',
    'none': 'No chats yet',
    'project': 'A project',
    'new': 'New chat',
    'conversation': 'A conversation',
    'answering': 'Answering',
    'context': 'With a passage',
    'next': 'Next question waiting',
    'listening': 'While listening',
    'unsent': 'Not sent',
    'offline': 'Offline',
    'unconnected': 'No AI account',
    'talk': 'Talk',
    'talkListening': 'Talk while listening',
    'live-connecting': 'Connecting',
    'live-listening': 'Listening',
    'live-thinking': 'Thinking',
    'live-speaking': 'Speaking',
    'live-interrupted': 'Interrupted',
    'live-muted': 'Muted',
    'live-reconnecting': 'Reconnecting',
    'live-lost': 'Connection lost',
    'live-denied': 'No microphone',
    'live-turns': 'A voice that takes turns',
    'live-asks': 'First time with a voice',
  };

  List<PreviewStep> get all => [
    for (final entry in stageScripts.entries)
      (
        title: entry.value.title,
        run: () => unawaited(show('stage-${entry.key}')),
      ),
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

  ChatStage? get stage => _find(
    (element) => element.widget is ChatStage,
    (element) => element.widget as ChatStage,
  );

  ChatDesk? get desk => stage?.rooms.desk;

  CouchTalkState? _television() => _find(
    (element) => element.widget is CouchTalk,
    (element) => (element as StatefulElement).state as CouchTalkState,
  );

  ChatSearch? get search => _find(
    (element) => element.widget is ChatsPage,
    (element) => ((element as StatefulElement).state as ChatsPageState).search,
  );

  void _unfold() => _find(
    (element) => element.widget is DockScroll,
    (element) => (element as StatefulElement).state as DockScrollState,
  )?.reset();

  void _enter(ChatRoom room) => _find(
    (element) => element.widget is ChatStage,
    (element) => (element as StatefulElement).state as ChatStageState,
  )?.enter(room);

  T? _find<T>(bool Function(Element element) wanted, T Function(Element) take) {
    T? found;
    void visit(Element element) {
      if (found != null) return;
      if (wanted(element)) {
        found = take(element);
        return;
      }
      element.visitChildren(visit);
    }

    root.currentContext?.visitChildElements(visit);
    return found;
  }

  WorkspaceControl? get workspace => _find(
    (element) =>
        element is StatefulElement && element.state is WorkspaceControl,
    (element) => (element as StatefulElement).state as WorkspaceControl,
  );

  ChatDock? get dock => _find(
    (element) => element.widget is ChatDock,
    (element) => element.widget as ChatDock,
  );

  LiveTalk? get talking => switch (dock?.live) {
    final now? when now.on.value => now,
    _ => null,
  };

  void talk() => dock?.talk?.call();

  Future<void> listen() async {
    await settled();
    final chat = desk;
    final book = dock?.live?.subject ?? chat?.chat.book;
    final app = workspace;
    if (chat == null || book == null || app == null) return;
    if (app.reading == null) app.listen(book);
    for (var i = 0; i < 80 && app.reading == null; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
      final view = _find(
        (element) => element.widget is ListenView,
        (element) => (element as StatefulElement).state,
      );
      if (view is! Minimizable || i < 16) continue;
      (view as Minimizable).minimize();
      break;
    }
    for (var i = 0; i < 60 && app.reading == null; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
    }
    final player = app.reading?.player;
    if (player != null && !player.canPause) player.toggle();
    app.showChat();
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

  Future<void> _perform(List<String> parts) async {
    final chat = desk;
    if (chat == null) return;
    final [name, ...at] = parts;
    if (at.isEmpty || script != name || talking == null) {
      if (talking case final now?) {
        await now.end();
        now.gone();
      }
      script = name;
      final id = stageScripts[name]!.book;
      final own =
          stageBook(id) ??
          client.books
              .where((book) => book['id'] == id)
              .map(
                (book) => CatalogBook.fromJson({
                  ...book,
                  ...stageScripts[name]!.reached,
                }),
              )
              .first;
      workspace?.showChat();
      chat
        ..clear()
        ..begin(own);
      chat.focus.unfocus();
      client.speaker = stageScripts[name]!.turns ? 'home' : 'chatgpt';
      client.allow(yes: true);
      await dock?.live?.findVoices();
      staged = null;
      talk();
    }
    if (at case [final beat, ...final cue]) {
      staged?.jump(int.parse(beat), cue.firstOrNull);
    }
  }

  Future<void> _think(List<String> parts) async {
    final [name, ...rest] = parts;
    final at = rest.isEmpty ? null : int.tryParse(rest.first);
    final opens = rest.contains('open');
    final replay = ThinkingReplay(
      thinkingScripts[name] ?? thinkingScripts.values.first,
      until: at,
    );
    final chat = desk;
    if (chat == null) return;
    if (name == 'picture' || name == 'voice') {
      return _aloud(replay, opens: opens, drawn: name == 'picture');
    }
    workspace?.showChat();
    if (chat.chat.responding) await chat.chat.stop();
    chat.focus.unfocus();
    final host = _find((element) => element.widget is ChatStage, (e) => e);
    if (host == null) return;
    Navigator.of(host).popUntil((route) => route.isFirst);
    if (rest.contains('lead')) {
      await chat.open('crossing', writing: false);
    } else {
      final book = chat.chat.book ?? await chat.session.catalog.book('test');
      chat
        ..clear()
        ..begin(book);
    }
    server.replay = replay;
    if (rest.contains('wait')) return chat.write(replay.script.question);
    chat.focus.unfocus();
    await chat.send(words: replay.script.question);
    if (!opens) return;
    await Future<void>.delayed(const Duration(milliseconds: 900));
    _find(
      (element) =>
          element.widget is ThinkingLead &&
          (ModalRoute.of(element)?.isCurrent ?? false),
      (element) => element.widget as ThinkingLead,
    )?.toggle();
  }

  Future<void> _aloud(
    ThinkingReplay replay, {
    required bool opens,
    required bool drawn,
  }) async {
    if (talking case final old?) {
      await old.end();
      old.gone();
    }
    if (drawn) {
      await _perform(['tomas', '0']);
      for (var i = 0; i < 200 && !(talking?.stage.opened ?? false); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
      }
      await Future<void>.delayed(const Duration(milliseconds: 3000));
      staged?.staged.ask(1, replay);
    } else {
      await show('live-thinking', replay: replay);
    }
    if (!opens) return;
    for (var i = 0; i < 200; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
      if (talking?.stage.thinking?.empty ?? true) continue;
      await Future<void>.delayed(const Duration(milliseconds: 1200));
      return talking?.stage.watch();
    }
  }

  Future<void> show(String name, {ThinkingReplay? replay}) async {
    if (name.startsWith('pace')) {
      timeDilation = double.parse(name.substring(4));
      return;
    }
    if (tv) return thinkOnTelevision(_television, server, name);
    final chat = desk;
    if (chat == null) return;
    if (name.startsWith('stage-')) {
      return _perform(name.substring(6).split(':'));
    }
    script = null;
    server.replay = talks.replay = null;
    if (name.startsWith('think-')) return _think(name.substring(6).split(':'));
    if (talking case final now?) {
      await now.end();
      now.gone();
    }
    talks
      ..replay = replay
      ..hold = null
      ..opened = 0;
    if (name.startsWith('live-')) {
      final state = name.substring(5);
      final turns = state == 'turns';
      client
        ..speaker = turns ? 'home' : 'chatgpt'
        ..allow(yes: state != 'asks');
      talks.hold = PreviewHold.values.asNameMap()[state];
      workspace?.showChat();
      chat.fresh();
      await dock?.live?.findVoices();
      talk();
      final next = switch (state) {
        'muted' => LivePhase.listening,
        'reconnecting' => LivePhase.ended,
        _ => null,
      };
      if (next == null) return;
      for (var i = 0; i < 80; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 50));
        final now = talking;
        if (now?.phase != next) continue;
        return state == 'muted' ? now?.toggleMute() : now?.tryAgain();
      }
      return;
    }
    client
      ..speaker = 'chatgpt'
      ..allow(yes: true);
    await dock?.live?.findVoices();
    workspace?.showChat();
    if (chat.chat.responding) await chat.chat.stop();
    chat.focus.unfocus();
    final host = _find((element) => element.widget is ChatStage, (e) => e);
    if (host != null) Navigator.of(host).popUntil((route) => route.isFirst);
    if (server.offline || !server.connected) {
      server.change(offline: false, connected: true);
      chat.reachable = true;
      await chat.chat.refreshModels();
    }
    server.change(slow: name.endsWith('loading'), fails: false);
    client.memory
      ..turnOff('test', off: false)
      ..onlyLater = name == 'space-later';
    server.history = switch (name) {
      'none' || 'space-new' => SampleHistory.none,
      'one' => SampleHistory.one,
      'heavy' || 'heavy-idle' => SampleHistory.heavy,
      'heavy-loose' => SampleHistory.heavyLoose,
      'heavy-gone' => SampleHistory.heavyGone,
      'heavy-bare' => SampleHistory.heavyBare,
      _ => SampleHistory.many,
    };
    final session = chat.session;
    _spot ??= session.readingSpot.value;
    if (session.readingSpot.value == null) session.rememberReading(_spot);
    chat.clear();
    if (search?.open ?? false) search?.stop();
    _unfold();
    if (name == 'return') {
      stage?.rooms.leave();
      stage?.toggleHistory(false);
      await chat.open('crossing');
      chat.write('Is the ferryman lying about the lower gate?');
      await Future<void>.delayed(const Duration(milliseconds: 600));
    }
    if (name == 'begun') {
      stage?.rooms.leave();
      stage?.toggleHistory(false);
      chat
        ..begin(
          CatalogBook.fromJson({
            'id': 'test',
            'title': 'The River Gate',
            'library': '',
          }),
        )
        ..write('Is the ferryman lying about the lower gate?');
      await chat.open('estuary');
      await Future<void>.delayed(const Duration(milliseconds: 600));
    }
    final page = stage!;
    final rooms = page.rooms..leave();
    final list =
        name.startsWith('heavy') ||
        const {
          'chats',
          'return',
          'begun',
          'space',
          'space-new',
          'space-later',
          'space-loading',
          'space-offline',
          'space-failed',
          'space-off',
          'known',
          'learned',
          'search',
          'one',
          'idle',
          'loading',
          'none',
          'project',
        }.contains(name);
    if (page.history != list) page.toggleHistory(list);
    rooms.fromList = false;
    if (list) {
      await rooms.load();
      for (final sample in sampleChats) {
        final held = rooms.chats?.any((chat) => chat.id == sample.id) ?? false;
        rooms.mark(sample.id, unread: held && sample.unread);
      }
      chat.writing.value = false;
      await Future<void>.delayed(const Duration(milliseconds: 60));
    }
    if (!name.toLowerCase().endsWith('listening')) {
      workspace?.stopListening();
    }
    switch (name) {
      case 'chats' || 'return' || 'begun' || 'one' || 'none' || 'loading':
        break;
      case 'heavy' || 'heavy-loose' || 'heavy-gone' || 'heavy-bare':
        break;
      case 'idle' || 'heavy-idle':
        chat.session.rememberReading(null);
      case 'long':
        await chat.open('estuary');
      case 'search':
        search
          ?..start()
          ..field.text = 'water';
      case 'space' || 'space-loading' || 'space-later':
        _enter(const BookRoom('test', 'The River Gate'));
      case 'space-new':
        _enter(const BookRoom('v6', 'The Watchmaker'));
      case 'space-offline':
        server.change(offline: true);
        chat.reachable = false;
        _enter(const BookRoom('test', 'The River Gate'));
      case 'space-failed':
        server.change(fails: true);
        _enter(const BookRoom('test', 'The River Gate'));
      case 'space-off':
        client.memory.turnOff('test', off: true);
        _enter(const BookRoom('test', 'The River Gate'));
      case 'learned':
        _enter(const BookRoom('test', 'The River Gate'));
        await Future<void>.delayed(const Duration(milliseconds: 1400));
        client.learn();
      case 'known':
        _enter(const BookRoom('test', 'The River Gate'));
        await Future<void>.delayed(const Duration(milliseconds: 700));
        _find(
          (element) => element.widget is RoomPage,
          (element) => (element as StatefulElement).state as RoomPageState,
        )?.showWhatIsKnown();
      case 'project':
        _enter(ProjectRoom(ChatProject(client.project(SampleProjects.water))));
      case 'talk':
        chat.fresh();
        talk();
      case 'talkListening':
        chat.fresh();
        await listen();
        talk();
      case 'listening':
        chat.fresh();
        await listen();
        await chat.open('crossing');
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
