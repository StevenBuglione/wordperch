import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_agents.dart';
import '../composer/desk.dart';
import '../composer/extras.dart';
import '../listening_dock.dart';
import 'motion.dart';
import 'session.dart';
import 'stage.dart';

class LiveTalk extends ChangeNotifier {
  LiveTalk(this.desk, {this.listening, this.read});
  final ChatDesk desk;
  final ListeningDock? listening;
  final ValueChanged<CatalogBook>? read;
  final motion = LiveMotion();
  final talkButton = GlobalKey();
  final buttonShown = ValueNotifier(false);
  LiveSession? session;
  VoiceDesk? voices;
  CatalogBook? book;
  OverlayEntry? _entry;
  bool expanded = false, captions = false, leaving = false, _resume = false;
  DateTime? started;

  bool get active => session != null && !leaving;

  void start(BuildContext context, StartLive open) {
    if (session != null) {
      expand();
      return;
    }
    desk.focus.unfocus();
    book = desk.book ?? desk.chat.book;
    final player = listening?.item?.player;
    _resume = player?.canPause ?? false;
    if (_resume) player!.pause();
    leaving = false;
    expanded = true;
    started = DateTime.now();
    session = open((
      thread: desk.chat.thread?['id'] as String?,
      book: desk.chat.thread?['book'] as String? ?? book?.id,
      title: desk.bookTitle,
    ))..addListener(_changed);
    unawaited(_findVoices());
    final entry = _entry = OverlayEntry(builder: (_) => LiveStage(this));
    Overlay.of(context, rootOverlay: true).insert(entry);
    notifyListeners();
  }

  Future<void> _findVoices() async {
    voices = await VoiceDesk.open(desk.session.api, desk.session.reader.id);
    if (session != null) notifyListeners();
  }

  void _changed() {
    if (session?.phase == LivePhase.ended && !leaving) unawaited(end());
    notifyListeners();
  }

  void expand() {
    desk.focus.unfocus();
    expanded = true;
    notifyListeners();
  }

  void minimise() {
    expanded = false;
    notifyListeners();
  }

  void showCaptions({required bool on}) {
    captions = on;
    notifyListeners();
  }

  void readBook() {
    final open = book;
    minimise();
    if (open != null) read?.call(open);
  }

  Future<void> end() async {
    final talk = session;
    if (talk == null || leaving) return;
    leaving = true;
    notifyListeners();
    final thread = await talk.end();
    if (thread != null && !desk.chat.busy) await desk.open(thread);
    if (expanded) {
      await Future<void>.delayed(const Duration(milliseconds: 320));
    }
    expanded = false;
    notifyListeners();
  }

  void gone() {
    session
      ?..removeListener(_changed)
      ..dispose();
    session = null;
    leaving = false;
    _entry
      ?..remove()
      ..dispose();
    _entry = null;
    final player = listening?.item?.player;
    if (_resume && player != null && !player.canPause) player.toggle();
    _resume = false;
    notifyListeners();
  }

  @override
  void dispose() {
    session
      ?..removeListener(_changed)
      ..dispose();
    session = null;
    _entry
      ?..remove()
      ..dispose();
    _entry = null;
    motion.dispose();
    buttonShown.dispose();
    super.dispose();
  }
}
