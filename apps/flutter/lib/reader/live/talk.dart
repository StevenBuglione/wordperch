import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/diagnostics/reports.dart';
import '../../data/voice_agents.dart';
import '../../data/voice_receipts.dart';
import '../../data/voice_wire.dart' show VoiceMuteWhy, VoicePlace, VoicePurpose;
import '../../domain/reader_citation.dart';
import '../../domain/screen_rest.dart';
import '../../domain/stage_event.dart';
import '../../domain/thinking.dart';
import '../../ui/orb_light.dart' show OrbColors;
import '../awake.dart';
import '../composer/desk.dart';
import '../composer/extras.dart';
import '../i18n/language.dart';
import '../intelligence/account_detail.dart';
import '../voice/call_sound.dart';
import '../voice/conversation.dart';
import '../voice/deeds.dart';
import '../voice/live.dart';
import '../voice/open_note.dart';
import '../voice/reader_hands.dart';
import '../voice/scope.dart';
import '../voice/sound_floor.dart';
import '../voice/status.dart';
import '../voice/talk.dart';
import '../voice/voice_choice.dart';
import '../voice/voice_colors.dart';
import 'back.dart';
import 'motion.dart';
import 'place.dart';
import 'stage.dart';
import 'stage/run.dart';

typedef ReadAt =
    Future<void> Function(
      CatalogBook book, [
      String? href,
      ReaderCitation? citation,
    ]);
typedef TalkPage = ({ReaderPlace place, VoiceDeeds deeds});
typedef TalkReason = ({VoicePurpose purpose, ReaderPlace place});
typedef _Face = ({
  LivePhase phase,
  LiveProblem? problem,
  bool muted,
  bool missed,
  LiveCaption? reader,
  LiveCaption? answer,
  int lines,
  bool playing,
  int? chapter,
  Thinking? thinking,
  Cited? cited,
  String? thread,
});

class LiveTalk extends ChangeNotifier
    with WidgetsBindingObserver
    implements Speaks {
  LiveTalk(
    this.desk, {
    this.read,
    this.listen,
    this.page,
    this.ended,
    this.cutOff,
  }) {
    desk.chat.addListener(_look);
    buttonShown.addListener(_offered);
    unawaited(findVoices());
  }
  final ChatDesk desk;
  final ReadAt? read;
  final ValueChanged<CatalogBook>? listen;
  final TalkPage? Function()? page;
  final ValueChanged<VoiceDeeds?>? ended;
  final ValueChanged<Speaks>? cutOff;
  late final _back = LiveBack(minimise);
  late final motion = LiveMotion(colors);
  (VoiceAgentInfo, String?)? trying;

  bool _disposing = false;

  @override
  void notifyListeners() {
    if (_disposing) return;
    DeviceReports.of(desk.session.api)?.over = on.value && expanded
        ? 'live_voice'
        : null;
    _back.cover(whole: on.value && expanded);
    super.notifyListeners();
  }

  late final stage = StageRun(this);
  late final note = OpenNote(
    (page, change, revision) =>
        desk.session.pages.reach(page, change, revision),
  );
  final talkButton = GlobalKey();
  final buttonShown = ValueNotifier(false);
  final _known = <String, CatalogBook>{};
  String? _looking;
  final on = ValueNotifier(false);
  final strips = <BuildContext>{};
  final _past = <VoiceLine>[];
  Conversation? talk;
  VoiceDesk? voices;
  VoiceAgents? _answer;
  late Future<void> _search;
  bool _missed = false;
  CatalogBook? book;
  OverlayEntry? _entry;
  Conversation Function(VoiceAgentInfo, VoiceDeeds?)? _create;
  VoiceDeeds? deeds, _done;
  SaveTalk? _save;
  CallSound? sound;
  VoiceChoice? choice;
  bool changing = false, voiceKept = false;
  int _choosings = 0;
  Timer? _told;
  _Face? _face;
  String? _thread, _from;
  TalkReason? _reason;
  bool expanded = false, leaving = false, asking = false;
  bool captions = false;
  bool lost = false;
  VoiceAgentInfo? _joined;
  int _opening = 0;
  Future<void> _goodbye = Future.value();
  bool _saved = false;
  bool _spoken = false, _wasOpen = false, _closed = false;
  bool _held = false, _heldOpen = false, _onPage = false;
  Speaks? _cut;

  bool get active => on.value && !leaving;
  bool get reachable => voices?.offer.current != null && !desk.offline;
  bool get held => _held;

  @override
  bool get sounding => active && !_held;

  @override
  bool get canCarryOn => active && _held;

  @override
  void giveWay() {
    if (!sounding) return;
    final now = talk;
    _held = true;
    _cut = null;
    _heldOpen = !_spoken || (now?.microphoneOpen ?? false);
    if (now != null && (now.canMute || now.answering || now.playing)) {
      now.quiet();
    }
    sound?.held = true;
    notifyListeners();
  }

  @override
  void carryOn() {
    if (!active) return;
    _cut = SoundFloor.shared.take(this) ?? _cut;
    if (!_held) return;
    _held = false;
    sound?.held = false;
    if (_heldOpen && _spoken && (talk?.canSpeak ?? false)) {
      unawaited(talk!.speak());
    }
    notifyListeners();
  }

  bool get ready =>
      on.value ||
      reachable && (subject != null || desk.chat.thread?['book'] is! String);
  CatalogBook? get subject {
    if (desk.chat.thread?['book'] case final String id) {
      return [
        desk.chat.book,
        desk.within,
        _known[id],
      ].nonNulls.where((book) => book.id == id).firstOrNull;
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

  VoiceAgentInfo? get agent => talk?.agent ?? _joined ?? voices?.offer.current;
  OrbColors get colors => switch (trying) {
    (final agent, final voice) => voiceColors(agent, voice),
    null => voiceColors(agent, agent?.voice),
  };
  LiveVoice? get state => talk?.state.value;
  bool get wentAway => muted && (talk?.wentAway ?? false);
  bool get muted => !leaving && _spoken && !(talk?.microphoneOpen ?? false);
  bool get canType => !leaving && (talk?.canType ?? false);
  bool get takesTurns => agent?.interrupts == false;

  LivePhase get phase {
    if (leaving) return LivePhase.ended;
    if (lost) return LivePhase.ended;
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

  String? stopped(ReaderStrings w) => lost ? talk?.stopped(w) : null;

  Future<void> findVoices() => _search = _findVoices();

  Future<void> _findVoices() async {
    final VoiceDesk? found;
    try {
      found = await openVoices(desk.session);
    } on Object catch (_) {
      if (_closed) return;
      _missed = true;
      notifyListeners();
      return;
    }
    if (_closed) return;
    _missed = false;
    _answer = found?.offer ?? const VoiceAgents(agents: []);
    if (found != null && found.offer.offered) {
      voices = found;
      unawaited(found.standBy());
    }
    notifyListeners();
  }

  bool get mayTalk => ready || !desk.offline && _answer == null;

  Future<bool> settled({Duration atMost = const Duration(seconds: 4)}) async {
    if (_missed && !ready) {
      _missed = false;
      unawaited(findVoices());
    }
    await _search.timeout(atMost, onTimeout: () {});
    return ready;
  }

  String whyNot(ReaderStrings w) {
    final offer = voices?.offer ?? _answer;
    if (offer == null) return w.talkUnsure;
    if (offer.off == true) return w.talkTurnedOff;
    if (offer.agents.isEmpty) return w.talkNoAgents;
    for (final agent in offer.agents) {
      if (agent.connectable) {
        return w.talkNeedsAccount(agent.provider ?? agent.name_);
      }
    }
    return offer.agents.map((agent) => agent.reason).nonNulls.firstOrNull ??
        w.talkUnready;
  }

  void _offered() {
    if (buttonShown.value) getReady();
  }

  void getReady() {
    if (!on.value && ready) unawaited(voices!.standBy());
  }

  void start(BuildContext context, {TalkReason? reason}) {
    if (on.value) return expand();
    if (!ready) return;
    _begin(
      context,
      subject,
      desk.chat.thread?['id'] as String?,
      reason: reason,
    );
  }

  void startOnPage(BuildContext context, CatalogBook? about) {
    if (on.value || !reachable) return;
    final now = desk.chat.thread;
    final same = now?['book'] == about?.id;
    _begin(context, about, same ? (now?['id'] as String?) : null, onPage: true);
  }

  void startAbout(BuildContext context, CatalogBook about, TalkReason reason) {
    if (on.value) return expand();
    if (!reachable) return;
    final now = desk.chat.thread;
    final same = now?['book'] == about.id;
    _begin(
      context,
      about,
      same ? (now?['id'] as String?) : null,
      reason: reason,
    );
  }

  void _begin(
    BuildContext context,
    CatalogBook? about,
    String? thread, {
    bool onPage = false,
    TalkReason? reason,
  }) {
    final offer = voices?.offer.current;
    if (offer == null) return;
    book = about;
    _reason = reason;
    _onPage = onPage;
    desk.focus.unfocus();
    _back.over(context);
    final language = Localizations.localeOf(context).toLanguageTag();
    final made = context.getInheritedWidgetOfExactType<VoiceScope>()?.create;
    final phone = sound = CallSound(voiceAudio(context));
    _create = (agent, deeds) => made != null
        ? made(agent, deeds, phone.line())
        : Conversation(
            desk.session.api.openReaderVoice,
            phone.line(),
            agent,
            language: language,
            deeds: deeds,
            measured: DeviceReports.of(desk.session.api)?.talked,
          );
    _save = ChatExtras.of(context)?.saveTalk;
    _held = false;
    _thread = thread;
    _from = desk.place;
    _past.clear();
    leaving = lost = _spoken = _saved = false;
    _joined = null;
    on.value = true;
    _cut = SoundFloor.shared.take(this);
    asking = offer.allowed == false;
    expanded = asking || !onPage;
    if (asking) choice = VoiceChoice(voices!);
    unawaited(_names(thread));
    WidgetsBinding.instance.addObserver(this);
    final entry = _entry = OverlayEntry(
      builder: (_) => StaysAwake(
        watch: this,
        need: () => on.value && expanded && phase != LivePhase.ended
            ? ScreenNeed.throughout
            : null,
        child: LiveStage(this),
      ),
    );
    Overlay.of(context, rootOverlay: true).insert(entry);
    if (!asking) unawaited(_open(offer));
    notifyListeners();
  }

  Future<void> _names(String? thread) async {
    try {
      await voices!.continues(thread);
    } on Object catch (_) {
      return;
    }
    if (!_closed) notifyListeners();
  }

  Future<void> _open(VoiceAgentInfo agent) async {
    _drop();
    _spoken = lost = false;
    final mine = ++_opening;
    _joined = agent;
    notifyListeners();
    try {
      final about = book, reason = _reason;
      final here = about == null ? null : page?.call();
      final place = about == null
          ? null
          : reason != null
          ? (
              bookId: about.id,
              href: reason.place.href,
              offset: reason.place.offset,
            )
          : here == null
          ? await talkPlace(desk, about.id)
          : (
              bookId: about.id,
              href: here.place.href,
              offset: here.place.offset,
            );
      if (mine != _opening || leaving || !on.value) return;
      deeds = place == null
          ? null
          : here?.deeds ??
                VoiceDeeds(
                  CallHands((
                    href: place.href,
                    offset: place.offset,
                  ), () => desk.session.pageOf(place.bookId)),
                  VoiceReceipts(desk.session.api),
                  able: const ['bookmark', 'note', 'undo'],
                );
      deeds?.addListener(notifyListeners);
      final now = talk = _create!(agent, deeds)
        ..watchesWork = true
        ..note = note
        ..finished = _finished;
      now
        ..addListener(_changed)
        ..state.addListener(_changed);
      notifyListeners();
      _reason = null;
      await now.start(place, thread: _thread, purpose: reason?.purpose);
    } on Object catch (_) {
      if (mine == _opening && !leaving) _broke();
    }
  }

  void _finished(VoicePlace? readsFrom) {
    final hands = deeds?.hands, about = book;
    unawaited(end());
    if (readsFrom == null) return;
    if (hands is! SessionHands) {
      if (about != null) listen?.call(about);
      return;
    }
    unawaited(_readOn(hands, (href: readsFrom.href, offset: readsFrom.offset)));
  }

  Future<void> _readOn(ReaderHands hands, ReaderPlace from) async {
    if (await hands.go(from)) await hands.play();
  }

  void _drop({bool aloud = false}) {
    _opening++;
    final now = talk;
    if (now == null) return;
    _thread = now.state.value.thread ?? _thread;
    _saved |= now.state.value.saves;
    _past.addAll(now.lines);
    now
      ..removeListener(_changed)
      ..state.removeListener(_changed);
    if (aloud) _goodbye = now.hangUp();
    now.dispose();
    talk = null;
    deeds?.removeListener(notifyListeners);
    _done = deeds ?? _done;
    deeds = null;
  }

  void _changed() {
    final now = talk;
    if (now == null || leaving) return;
    if (now.phase == TalkPhase.ready && !_spoken) {
      _spoken = true;
      if (now.canSpeak && !_held) {
        unawaited(now.speak());
        return;
      }
    }
    final broken =
        now.phase == TalkPhase.dropped ||
        now.phase == TalkPhase.denied &&
            !now.microphoneDenied &&
            now.refusal == null;
    if (broken && !lost) return _broke();
    final shown = now.state.value;
    final face = (
      phase: shown.phase,
      problem: shown.problem,
      muted: shown.muted,
      missed: shown.missed,
      reader: shown.reader,
      answer: shown.answer,
      lines: now.lines.length,
      playing: now.playing,
      chapter: shown.chapter,
      thinking: shown.thinking,
      cited: shown.cited,
      thread: shown.thread,
    );
    if (face == _face) return;
    _face = face;
    notifyListeners();
  }

  void _broke() {
    lost = true;
    notifyListeners();
  }

  void tryAgain() {
    final now = talk;
    if (problem == LiveProblem.microphone || problem == LiveProblem.unopened) {
      return now?.openMicrophone();
    }
    final wanted = agent;
    lost = _spoken = false;
    if (now?.phase == TalkPhase.dropped) {
      now!.resume();
    } else if (wanted != null) {
      unawaited(_open(wanted));
    }
    notifyListeners();
  }

  void toggleMute() {
    if (_held) {
      _heldOpen = true;
      return carryOn();
    }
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

  String? get signedOut => switch (talk) {
    final now? when problem == LiveProblem.refused => now.signedOut,
    _ => null,
  };

  Future<void> openAccount() async {
    final account = signedOut, page = _back.page;
    if (account == null || page == null) return;
    unawaited(end());
    if (!await openAiAccount(page, desk.session, account)) await desk.connect();
    await findVoices();
  }

  Future<void> signIn() async {
    minimise();
    await desk.connect();
    await findVoices();
  }

  void choose() {
    _choosings++;
    choice ??= VoiceChoice(voices!);
    changing = voiceKept = false;
    _told?.cancel();
    final now = talk;
    if (now == null || _wasOpen) return;
    _wasOpen = now.microphoneOpen;
    now.interrupt();
    if (now.canMute) now.mute(VoiceMuteWhy.choosing);
  }

  Future<void> chosen() async {
    final picked = choice;
    if (picked == null) return;
    final mine = ++_choosings;
    final saving = picked.save(agreed: asking);
    changing = !asking && picked.saving;
    notifyListeners();
    final saved = await saving;
    if (mine != _choosings || choice != picked) return;
    choice = null;
    final changed = picked.changed;
    changing = false;
    final wanted = voices?.offer.current;
    if (_closed || leaving || !on.value || wanted == null) return;
    if (asking || changed) {
      if (asking && _onPage) expanded = false;
      asking = false;
      unawaited(_open(wanted));
    } else if (_wasOpen && (talk?.canSpeak ?? false)) {
      unawaited(talk!.speak());
    }
    _wasOpen = false;
    if (!saved) _tellKept();
    notifyListeners();
  }

  void _tellKept() {
    voiceKept = true;
    _told = Timer(const Duration(seconds: 7), () {
      voiceKept = false;
      if (!_closed) notifyListeners();
    });
  }

  void _keepChoice() {
    final picked = choice;
    _choosings++;
    choice = null;
    changing = voiceKept = _wasOpen = false;
    _told?.cancel();
    if (picked != null) unawaited(picked.save());
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.hidden) unawaited(choice?.save());
    final now = talk;
    if (now == null) return;
    switch (state) {
      case AppLifecycleState.hidden ||
          AppLifecycleState.paused ||
          AppLifecycleState.detached:
        now.interrupt(background: true);
      case AppLifecycleState.resumed:
        if (now.phase == TalkPhase.paused) now.resume();
      case AppLifecycleState.inactive:
        return;
    }
  }

  void expand() {
    desk.focus.unfocus();
    expanded = true;
    carryOn();
    notifyListeners();
  }

  void cover({required bool whole}) {
    final entry = _entry;
    if (entry != null) entry.opaque = whole;
  }

  void minimise() {
    expanded = false;
    notifyListeners();
  }

  void stageChanged() => notifyListeners();

  void showCaptions({required bool on}) {
    captions = on;
    notifyListeners();
  }

  void readContents() {
    final open = deeds?.chapterList;
    if (open == null) return;
    minimise();
    open();
  }

  Future<void> readSource(StageEvent source) async {
    final (open, place) = (book, source.place);
    if (open == null || place == null) return;
    final anchor = '${place.href}#${place.start}';
    final quote = source.quote;
    minimise();
    await read?.call(
      open,
      anchor,
      quote == null
          ? null
          : ReaderCitation(open.id, anchor, quote, end: place.end),
    );
    if (!_closed && active && !expanded && !_held) expand();
  }

  Future<void> end() async {
    if (!on.value || leaving) return;
    leaving = true;
    _keepChoice();
    final moments = [
      for (final event in stage.show.kept()) event.toKept(by: agent?.name_),
    ];
    _drop(aloud: true);
    notifyListeners();
    try {
      final thread = _saved ? _thread : await _keep(moments);
      if (thread != null && !desk.chat.busy && desk.place == _from) {
        await desk.open(thread, writing: false);
      }
    } on Object catch (_) {}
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

  Future<String?> _keep(List<Map<String, Object?>> moments) async {
    final said = [
      for (final line in _past)
        if (line.text.trim().isNotEmpty) line,
    ];
    if (said.isEmpty) return null;
    return _save?.call(
      thread: _thread,
      book: book?.id,
      lines: said,
      moments: moments,
    );
  }

  void gone() {
    if (!on.value) return;
    _keepChoice();
    _drop();
    final left = sound?.close();
    sound = null;
    if (left != null) _goodbye = left;
    _face = null;
    leaving = asking = false;
    WidgetsBinding.instance.removeObserver(this);
    _entry
      ?..remove()
      ..dispose();
    _entry = null;
    on.value = false;
    SoundFloor.shared.leave(this);
    _held = false;
    final cut = _cut;
    _cut = null;
    final done = _done;
    _done = null;
    unawaited(
      _goodbye.then((_) {
        if (_closed) return;
        ended?.call(done);
        if (cut != null && cut.canCarryOn && !on.value) cutOff?.call(cut);
      }),
    );
    notifyListeners();
  }

  @override
  void dispose() {
    _disposing = true;
    desk.chat.removeListener(_look);
    _back.close();
    gone();
    DeviceReports.of(desk.session.api)?.over = null;
    _closed = true;
    stage.dispose();
    motion.dispose();
    note.dispose();
    buttonShown.dispose();
    on.dispose();
    super.dispose();
  }
}
