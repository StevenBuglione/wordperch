import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/voice_agents.dart';
import '../composer/desk.dart';
import '../composer/extras.dart';
import '../i18n/language.dart';
import '../listening_dock.dart';
import '../voice/conversation.dart';
import '../voice/live.dart';
import '../voice/scope.dart';
import '../voice/status.dart';
import '../voice/talk.dart';
import 'motion.dart';
import 'place.dart';
import 'slots.dart';
import 'stage.dart';

typedef _Face = ({
  LivePhase phase,
  LiveProblem? problem,
  bool muted,
  LiveCaption? reader,
  LiveCaption? answer,
  int lines,
  bool playing,
});

class LiveTalk extends ChangeNotifier with WidgetsBindingObserver {
  LiveTalk(
    this.desk, {
    this.listening,
    this.read,
    this.slots = const LiveSlots(),
  }) {
    desk.chat.addListener(_look);
    unawaited(findVoices());
  }
  static const _tries = 3;
  final ChatDesk desk;
  final ListeningDock? listening;
  final ValueChanged<CatalogBook>? read;
  final LiveSlots slots;
  final motion = LiveMotion();
  final talkButton = GlobalKey();
  final writeButton = GlobalKey();
  final buttonShown = ValueNotifier(false), writeShown = ValueNotifier(false);
  final _known = <String, CatalogBook>{};
  String? _looking;
  final on = ValueNotifier(false);
  final strips = <BuildContext>{};
  final _past = <VoiceLine>[];
  Conversation? talk;
  VoiceDesk? voices;
  CatalogBook? book;
  OverlayEntry? _entry;
  Conversation Function(VoiceAgentInfo)? _create;
  SaveTalk? _save;
  Timer? _again;
  _Face? _face;
  String? _thread;
  int _tried = 0;
  bool expanded = false, captions = true, leaving = false, asking = false;
  bool lost = false;
  bool _resume = false, _spoken = false, _wasOpen = false, _closed = false;

  bool get active => on.value && !leaving;
  bool get ready =>
      on.value ||
      voices?.offer.current != null && subject != null && !desk.offline;
  CatalogBook? get subject {
    if (desk.chat.thread?['book'] case final String id) {
      return desk.chat.book?.id == id ? desk.chat.book : _known[id];
    }
    return desk.book ?? desk.chat.book;
  }

  void _look() {
    final id = desk.chat.thread?['book'];
    if (id is! String || id == _looking || subject != null) return;
    _looking = id;
    unawaited(_find(id));
  }

  Future<void> _find(String id) async {
    try {
      _known[id] = await desk.session.catalog.book(id);
      if (!_closed) notifyListeners();
    } on Object catch (_) {
      if (_looking == id) _looking = null;
    }
  }

  bool get retrying => _again != null || _tried > 0 && !lost;
  VoiceAgentInfo? get agent => talk?.agent ?? voices?.offer.current;
  LiveVoice? get state => talk?.state.value;
  bool get muted => _spoken && !(talk?.microphoneOpen ?? false);
  bool get canType => !leaving && (talk?.canType ?? false);
  bool get takesTurns => agent?.interrupts == false;

  LivePhase get phase {
    if (leaving) return LivePhase.ended;
    if (lost) return LivePhase.ended;
    if (retrying) return LivePhase.reconnecting;
    final now = state;
    if (now == null || !_spoken && now.phase == LivePhase.muted) {
      return LivePhase.connecting;
    }
    return now.phase;
  }

  LiveProblem? get problem => leaving
      ? null
      : lost
      ? LiveProblem.dropped
      : retrying
      ? null
      : state?.problem;

  bool get answering {
    final now = talk;
    return now != null &&
        now.hearing.trim().isEmpty &&
        now.lines.isNotEmpty &&
        !now.lines.last.reader;
  }

  String? refusal(ReaderStrings w) {
    final now = talk;
    if (lost || now?.phase != TalkPhase.denied) return null;
    return now!.status(w);
  }

  Future<void> findVoices() async {
    final found = await voiceDesk(desk.session);
    if (_closed || found == null) return;
    voices = found;
    notifyListeners();
  }

  void start(BuildContext context) {
    if (on.value) return expand();
    final offer = voices?.offer.current;
    book = subject;
    if (offer == null || book == null) return;
    desk.focus.unfocus();
    final language = Localizations.localeOf(context).toLanguageTag();
    final made = context.getInheritedWidgetOfExactType<VoiceScope>()?.create;
    final audio = made == null ? voiceAudio(context) : null;
    _create =
        made ??
        (agent) => Conversation(
          desk.session.api.openReaderVoice,
          audio!,
          agent,
          language: language,
        );
    _save = ChatExtras.of(context)?.saveTalk;
    final player = listening?.item?.player;
    _resume = player?.canPause ?? false;
    if (_resume) player!.pause();
    _thread = desk.chat.thread?['id'] as String?;
    _past.clear();
    leaving = lost = _spoken = false;
    _tried = 0;
    expanded = on.value = true;
    asking = offer.allowed == false;
    WidgetsBinding.instance.addObserver(this);
    final entry = _entry = OverlayEntry(builder: (_) => LiveStage(this));
    Overlay.of(context, rootOverlay: true).insert(entry);
    if (!asking) unawaited(_open(offer));
    notifyListeners();
  }

  Future<void> _open(VoiceAgentInfo agent) async {
    _drop();
    _spoken = lost = false;
    final now = talk = _create!(agent);
    now
      ..addListener(_changed)
      ..state.addListener(_changed);
    notifyListeners();
    try {
      final place = await talkPlace(desk, book!.id);
      if (now == talk) await now.start(place);
    } on Object catch (_) {
      if (now == talk) _retry();
    }
  }

  void _drop() {
    final now = talk;
    if (now == null) return;
    _past.addAll(now.lines);
    now
      ..removeListener(_changed)
      ..state.removeListener(_changed)
      ..dispose();
    talk = null;
  }

  void _changed() {
    final now = talk;
    if (now == null || leaving) return;
    if (now.phase == TalkPhase.ready && !_spoken) {
      _spoken = true;
      _tried = 0;
      if (now.canSpeak) {
        unawaited(now.speak());
        return;
      }
    }
    final broken =
        now.phase == TalkPhase.dropped ||
        now.phase == TalkPhase.denied &&
            !now.microphoneDenied &&
            now.refusal == null;
    if (broken && !lost && _again == null) _retry();
    final shown = now.state.value;
    final face = (
      phase: shown.phase,
      problem: shown.problem,
      muted: shown.muted,
      reader: shown.reader,
      answer: shown.answer,
      lines: now.lines.length,
      playing: now.playing,
    );
    if (face == _face) return;
    _face = face;
    notifyListeners();
  }

  void _retry() {
    if (_tried >= _tries) {
      lost = true;
      _tried = 0;
      notifyListeners();
      return;
    }
    _tried++;
    _again = Timer(Duration(milliseconds: 700 * _tried), () {
      _again = null;
      final now = talk;
      if (now == null || leaving) return;
      _spoken = false;
      if (now.phase == TalkPhase.dropped) {
        now.resume();
      } else {
        unawaited(_open(now.agent));
      }
    });
    notifyListeners();
  }

  void tryAgain() {
    final now = agent;
    if (now == null) return;
    _tried = 0;
    unawaited(_open(now));
  }

  void toggleMute() {
    final now = talk;
    if (now == null) return;
    if (now.canMute) {
      now.mute();
    } else if (now.canSpeak) {
      unawaited(now.speak());
    }
  }

  void interrupt() => talk?.interrupt();

  void type(String words) => talk?.type(words);

  Future<void> signIn() async {
    minimise();
    await desk.connect();
    await findVoices();
  }

  void hush() {
    final now = talk;
    if (now == null) return;
    _wasOpen = now.microphoneOpen;
    now.interrupt();
    if (now.canMute) now.mute();
  }

  void chosen({required bool changed}) {
    final wanted = voices?.offer.current;
    if (wanted == null) return;
    if (asking || changed) {
      asking = false;
      _tried = 0;
      unawaited(_open(wanted));
    } else if (_wasOpen && (talk?.canSpeak ?? false)) {
      unawaited(talk!.speak());
    }
    _wasOpen = false;
    notifyListeners();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    final now = talk;
    if (now == null) return;
    switch (state) {
      case AppLifecycleState.hidden ||
          AppLifecycleState.paused ||
          AppLifecycleState.detached:
        if (now.phase == TalkPhase.paused) return;
        _wasOpen = now.microphoneOpen;
        now.interrupt(background: true);
      case AppLifecycleState.resumed:
        if (now.phase != TalkPhase.paused) return;
        now.resume();
        if (_wasOpen && now.canSpeak) unawaited(now.speak());
        _wasOpen = false;
      case AppLifecycleState.inactive:
        return;
    }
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
    if (!on.value || leaving) return;
    leaving = true;
    _again?.cancel();
    _again = null;
    _drop();
    notifyListeners();
    final said = [
      for (final line in _past)
        if (line.text.trim().isNotEmpty) line,
    ];
    if (said.isNotEmpty) {
      try {
        final thread = await _save?.call(
          thread: _thread,
          book: book?.id,
          lines: said,
        );
        if (thread != null && !desk.chat.busy) await desk.open(thread);
      } on Object catch (_) {}
    }
    if (expanded) {
      await Future<void>.delayed(const Duration(milliseconds: 260));
    }
    if (_closed || !leaving) return;
    if (!expanded) {
      gone();
    } else {
      expanded = false;
      notifyListeners();
    }
  }

  void gone() {
    if (!on.value) return;
    _again?.cancel();
    _again = null;
    _drop();
    _face = null;
    leaving = asking = false;
    WidgetsBinding.instance.removeObserver(this);
    _entry
      ?..remove()
      ..dispose();
    _entry = null;
    on.value = false;
    final player = listening?.item?.player;
    if (_resume && player != null && !player.canPause) player.toggle();
    _resume = false;
    notifyListeners();
  }

  @override
  void dispose() {
    _resume = false;
    desk.chat.removeListener(_look);
    gone();
    _closed = true;
    motion.dispose();
    buttonShown.dispose();
    writeShown.dispose();
    on.dispose();
    super.dispose();
  }
}
