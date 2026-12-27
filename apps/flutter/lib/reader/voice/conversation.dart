import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../../data/api.dart' show Json;
import '../../data/voice_agents.dart';
import '../../data/voice_wire.dart';
import '../../domain/helper_suggestion.dart';
import '../../domain/notebook/clear_view.dart';
import '../../domain/stage_event.dart';
import '../../domain/thinking.dart';
import '../../domain/voice_playback.dart';
import '../../domain/voice_quality.dart';
import '../live/stage/feed.dart';
import 'audio.dart';
import 'deeds.dart';
import 'linger.dart';
import 'live.dart';
import 'open_note.dart';
import 'tones.dart';

enum TalkPhase {
  connecting,
  ready,
  listening,
  thinking,
  answering,
  timedOut,
  dropped,
  paused,
  denied,
  ended,
}

typedef VoiceLine = ({bool reader, String text, bool stopped});
typedef Passage = ({String bookId, String href, int offset});
typedef VoiceActions = Map<String, Future<bool> Function()>;
typedef Acted = ({String action, bool done});
typedef Measured = void Function(VoiceQuality quality, int moves);

const _pause = Duration(milliseconds: 600);
const _handOver = Duration(seconds: 2);
const _soundIsLate = 1000;
const _wholeAnswer = 0x7fffffff;

class Conversation extends ChangeNotifier implements StageFeed {
  Conversation(
    this._open,
    this._audio,
    this.agent, {
    this.simulated = false,
    this.language = '',
    this.actions = const {},
    this.deeds,
    this.measured,
    int Function()? now,
  }) : _now = now ?? _since(Stopwatch()..start());
  static int Function() _since(Stopwatch watch) =>
      () => watch.elapsedMilliseconds;
  final int Function() _now;
  final bool simulated;
  final String language;
  final VoiceActions actions;
  final VoiceDeeds? deeds;
  final Measured? measured;
  VoiceQuality? _quality;
  int _moves = 0;
  final Future<VoiceWire> Function() _open;
  final VoiceAudio _audio;
  final VoiceAgentInfo agent;
  String get account => agent.name_;
  TalkPhase phase = TalkPhase.ended;
  final lines = <VoiceLine>[];
  String hearing = '';
  String? refusal, dropCode;
  bool missed = false;
  String? get signedOut => refusal == 'signed_out' ? agent.account : null;
  Acted? acted;
  Set<String> _offered = const {};
  bool spoken = true, playing = false;
  bool microphoneDenied = false, microphoneFailed = false;
  bool _rang = false;
  int _ringing = 0;
  bool _noAnswer = false, _partial = false;
  bool _answeredTurn = false, _mayPlayTail = false;
  Passage? _at;
  bool _begunAt = false;
  int _session = 0, _take = 0, _output = 0;
  int _stopping = 0, _stopped = 0, _sounding = 0;
  bool _numbered = false;
  bool _live = false, _microphone = false, _talkedOver = false, _again = false;
  bool _begun = false;
  int _turn = 0, _saying = 0;
  final _starts = <int, int>{};
  final _clock = PlayClock();
  final _ears = PlayClock(holds: 240, behind: 300);
  final _linger = Linger();
  final _shows = StreamController<StageEvent>.broadcast();
  int _finishedAt = 0;
  bool working = false, saves = false, wentAway = false;
  bool watchesWork = false, sharesWork = false;
  bool drawsCards = false;
  HelperSuggestion? suggestion;
  OpenNote? _note;
  NoteSpot? _toldNote;
  bool _followsNote = false;
  Future<void> _painting = Future.value();
  Thinking thinking = Thinking.none;
  ThinkingLog _work = ThinkingLog();
  int? chapter;
  String? thread;
  VoicePurpose? purpose;
  bool _readerStarts = false;
  void Function(VoicePlace? readsFrom)? finished;
  int _reported = 0;
  final _quoted = <StageEvent>[];
  VoiceWire? _wire;
  Timer? _timer, _meter;
  late final _state = ValueNotifier<LiveVoice>(liveVoice(this));
  ValueListenable<LiveVoice> get state => _state;
  bool get noAnswer => _noAnswer;
  bool get continuous => _live;
  bool get microphoneOpen => _live ? _microphone : phase == TalkPhase.listening;
  bool get muted => _live && _begun && !_microphone;
  bool get talkedOver => _talkedOver;
  VoicePurpose? get waitsFor =>
      _readerStarts && lines.isEmpty && hearing.isEmpty ? purpose : null;
  bool get reconnecting => _again;
  bool get unfinished => _partial;
  bool get _idle => phase == TalkPhase.ready || phase == TalkPhase.timedOut;
  bool get _holding => _idle || answering || phase == TalkPhase.listening;
  bool get canType =>
      agent.typed &&
      (_idle ||
          _live && _holding ||
          phase == TalkPhase.denied && microphoneDenied);
  bool get canSpeak =>
      !microphoneDenied && (_idle || _live && !_microphone && answering);
  bool get canMute => _live && _microphone;
  bool get answering =>
      phase == TalkPhase.thinking || phase == TalkPhase.answering;

  @override
  void notifyListeners() {
    _publish();
    super.notifyListeners();
  }

  int get _audible => _now() - _audio.delay;

  void _publish() => _state.value = liveVoice(
    this,
    input: _ears.level(_now()),
    output: _clock.level(_audible),
    lingers: _linger.phase,
  );

  void _meters() =>
      _meter ??= Timer.periodic(const Duration(milliseconds: meterStep), (_) {
        _publish();
        if (!playing && !microphoneOpen && _clock.quiet(_audible)) _still();
      });

  void _still() {
    _meter?.cancel();
    _meter = null;
  }

  @override
  Stream<StageEvent> get events => _shows.stream;

  @override
  bool get canInterrupt => agent.interrupts;

  @override
  bool get canTouch => agent.typed;

  @override
  StagePoint get heard {
    final last = lines.isEmpty || lines.last.reader ? '' : lines.last.text;
    final sounding = _clock.answer == _saying;
    final silent = !spoken || _now() - _finishedAt > _soundIsLate;
    final sound = sounding ? _clock.milliseconds(_audible) : 0;
    return (
      answer: _saying,
      at: !spoken
          ? last.length
          : sounding
          ? heardPart(last, _clock.heard(_audible)).length
          : 0,
      sound: spoken ? sound : _wholeAnswer,
      finished: !_partial && !playing && _answeredTurn && (sounding || silent),
    );
  }

  Cited? get cited {
    final now = heard;
    for (final one in _quoted.reversed) {
      if (one.answer != now.answer || one.at > now.at) continue;
      return (chapter: one.chapter, quote: one.quote ?? '', place: one.place!);
    }
    return null;
  }

  set note(OpenNote? next) {
    _note?.removeListener(_turned);
    _note = next?..addListener(_turned);
  }

  void _turned() {
    final at = _note?.at;
    if (!_followsNote || _wire == null || at == _toldNote) return;
    _toldNote = at;
    _send(VoicePage(page: at?.page, block: at?.block));
  }

  void _paint(VoiceWrote wrote) {
    final mine = _session;
    _painting = _painting.then((_) async {
      Sight? sight;
      try {
        sight = await _note?.shows(wrote.page, wrote.change, wrote.revision);
      } on Object catch (_) {}
      if (sight == null || mine != _session) return;
      _send(
        VoicePainted(
          number: wrote.number,
          outOfSight: switch (sight) {
            Sight.showing => null,
            Sight.above => VoiceOutOfSight.above,
            Sight.below => VoiceOutOfSight.below,
          },
        ),
      );
    });
  }

  void _report(int at) {
    if (!saves || _wire == null || _saying <= _reported) return;
    _reported = _saying;
    _send(VoicePlayed(answer: _saying, at: at));
  }

  @override
  void touched(StageTouch touch) {
    final words = _limit(touch.words.trim(), 200);
    final message = VoiceTouch(
      surface: touch.surface,
      thing: touch.thing,
      value: touch.value,
      words: words.isEmpty ? null : words,
    );
    if (_wire == null) return;
    if (touch.value is! num) {
      if (!canType || words.isEmpty) return;
      if (answering || playing || working) _cancel(listening: true);
      _asked(words);
    }
    _send(message);
  }

  void _finished() {
    final said = lines.last.text.length;
    if (said > 0 && (!spoken || _clock.answer == _saying)) _report(said);
    if (_live) _linger.keep(LivePhase.speaking, _pause, _publish);
    _rest();
  }

  void _rest() =>
      _enter(_live && _microphone ? TalkPhase.listening : TalkPhase.ready);

  void _giveUp() {
    if (_microphone && !agent.interrupts) _send(const VoiceListen());
    _rest();
  }

  void _enter(TalkPhase next) {
    _timer?.cancel();
    missed = false;
    if (next == TalkPhase.thinking) _quality?.asks(_now());
    phase = next;
    if (_live) {
      if (answering && !playing) {
        _timer = Timer(const Duration(seconds: 20), _giveUp);
      }
    } else if (next == TalkPhase.listening || next == TalkPhase.thinking) {
      _timer = Timer(
        Duration(seconds: next == TalkPhase.listening ? 8 : 20),
        () {
          _cancel();
          _noAnswer = next == TalkPhase.thinking;
          _enter(TalkPhase.timedOut);
        },
      );
    } else if (next == TalkPhase.answering && !playing) {
      _timer = Timer(const Duration(seconds: 20), () {
        _cancel();
        _noAnswer = false;
        _enter(TalkPhase.timedOut);
      });
    }
    notifyListeners();
  }

  void _send(VoiceClientMessage message) => _wire?.send(encodeVoice(message));
  VoiceReplies get _mode => spoken ? VoiceReplies.spoken : VoiceReplies.text;
  Future<void> start(
    Passage? at, {
    String? thread,
    VoicePurpose? purpose,
  }) async {
    if (phase != TalkPhase.ended && phase != TalkPhase.dropped) return;
    _at = at;
    this.thread = thread;
    this.purpose = purpose;
    _readerStarts = false;
    _begunAt = true;
    refusal = dropCode = null;
    missed = false;
    _again = phase == TalkPhase.dropped;
    _stopping = _stopped = _sounding = _turn = _saying = _reported = 0;
    _numbered = _live = _talkedOver = _begun = saves = false;
    _rang = microphoneFailed = false;
    _ringing = 0;
    sharesWork = _followsNote = false;
    _wonder();
    _quoted.clear();
    _starts.clear();
    _works(on: false);
    _linger.drop();
    _offered = const {};
    wentAway = false;
    _answeredTurn = false;
    _mayPlayTail = false;
    final mine = ++_session;
    _quality = VoiceQuality(_now());
    _moves = _moved;
    _enter(TalkPhase.connecting);
    try {
      final wire = await _open();
      if (_session != mine) {
        wire.close();
        return;
      }
      _wire = wire;
      wire.frames.listen(
        (frame) {
          if (mine == _session) _receive(frame);
        },
        onError: (Object _) {
          if (mine == _session) _lost();
        },
        onDone: () {
          if (mine == _session) _lost();
        },
        cancelOnError: true,
      );
      final note = _toldNote = _note?.at;
      _send(
        VoiceOpen(
          bookId: at?.bookId,
          href: at?.href,
          offset: at?.offset,
          replies: _mode,
          agent: agent.id.isEmpty ? null : agent.id,
          language: language.isEmpty ? null : language,
          actions: _able.isEmpty ? null : _able,
          numbered: true,
          tracked: deeds == null ? null : true,
          until: deeds?.until,
          live: true,
          shows: true,
          thinks: watchesWork ? true : null,
          cards: drawsCards ? true : null,
          saves: true,
          thread: thread,
          purpose: purpose,
          pages: _note == null ? null : true,
          page: note?.page,
          block: note?.block,
        ),
      );
    } on Object {
      if (_session == mine) _lost();
    }
  }

  List<String> get _able => [
    for (final action in agent.actions)
      if ((deeds?.able.contains(action) ?? false) ||
          actions.containsKey(action))
        action,
  ];

  void _lost({bool denied = false}) {
    denied = denied || phase == TalkPhase.connecting;
    final rings = _rang && !denied;
    _disconnect(keepsPhone: rings);
    if (rings) {
      final mine = _session;
      _audio.chime(
        hangUpTone,
        over: () {
          if (mine == _session) _audio.stopHearing();
        },
      );
    }
    if (denied) microphoneDenied = false;
    _enter(denied ? TalkPhase.denied : TalkPhase.dropped);
  }

  void resume() {
    if (phase == TalkPhase.dropped && _begunAt) {
      unawaited(start(_at, thread: thread));
    } else if (phase == TalkPhase.paused || phase == TalkPhase.timedOut) {
      _enter(TalkPhase.ready);
    }
  }

  void _stopHearing({bool keepsPhone = false}) {
    _take++;
    _microphone = false;
    _ears.clear();
    hearing = '';
    if (!keepsPhone) _audio.stopHearing();
  }

  void _silence() {
    _output++;
    playing = false;
    _linger.drop();
    _clock.clear();
    if (!microphoneOpen) _still();
    _audio.silence();
  }

  void _keepHeard() {
    if (!playing || lines.isEmpty || lines.last.reader) return;
    final said = lines.last.text;
    final heard = heardPart(said, _clock.heard(_audible));
    if (heard == said) return;
    lines.removeLast();
    _partial = false;
    if (heard.isNotEmpty) {
      lines.add((reader: false, text: heard, stopped: true));
    }
  }

  void _cancel({bool listening = false, bool keepsPhone = false}) {
    _works(on: false);
    if (!listening) _stopHearing(keepsPhone: keepsPhone);
    _hush();
    if (_numbered && _wire != null) _stopping++;
    _send(const VoiceCancel());
  }

  void _hush() {
    if (_partial || playing) _report(heard.at);
    if (_live) _keepHeard();
    _silence();
    _answeredTurn = false;
    _mayPlayTail = false;
    if (_partial) {
      lines.last = (reader: false, text: lines.last.text, stopped: true);
      _partial = false;
    }
  }

  void interrupt({bool background = false}) {
    if (_live && !background) {
      if (!answering && !playing && !working) return;
      _cancel(listening: true);
      _rest();
      return;
    }
    if (phase != TalkPhase.listening && !answering && !_microphone) return;
    wentAway |= background && _microphone;
    _cancel();
    if (_live) _send(const VoiceMute(why: VoiceMuteWhy.away));
    _enter(background ? TalkPhase.paused : TalkPhase.ready);
  }

  void mute([VoiceMuteWhy why = VoiceMuteWhy.reader]) {
    if (!canMute) return;
    if (!playing) _linger.drop();
    _stopHearing();
    _send(VoiceMute(why: why));
    if (phase == TalkPhase.listening) {
      _enter(TalkPhase.ready);
    } else {
      notifyListeners();
    }
  }

  void quiet([VoiceMuteWhy why = VoiceMuteWhy.sound]) {
    if (_wire == null) return;
    if (_microphone) {
      _stopHearing();
      _send(VoiceMute(why: why));
    }
    if (answering || playing) _cancel(listening: true);
    _enter(TalkPhase.ready);
  }

  void choose(bool aloud) {
    if (aloud == spoken || phase == TalkPhase.ended) return;
    spoken = aloud;
    _send(VoiceChooseReplies(mode: _mode));
    if (!spoken) {
      _mayPlayTail = false;
      if (playing) {
        _silence();
        if (!_partial && phase == TalkPhase.answering) {
          _rest();
          return;
        }
      }
    }
    notifyListeners();
  }

  bool _passes(int take) =>
      take == _take &&
      (_live
          ? _microphone && (agent.interrupts || phase != TalkPhase.answering)
          : phase == TalkPhase.listening);

  void _capture(int take, Uint8List bytes) {
    if (bytes.isEmpty || !_passes(take) || _now() < _ringing) return;
    _wire?.send(bytes);
    _ears.add(0, bytes, _now());
  }

  Future<void> speak() async {
    if (!canSpeak) return;
    if (deeds?.hands case final hands? when hands.playing) hands.pause();
    final over = _live && answering;
    final take = ++_take;
    _microphone = _begun = true;
    microphoneFailed = wentAway = false;
    if (over) {
      notifyListeners();
    } else {
      _answeredTurn = false;
      _mayPlayTail = false;
      _enter(TalkPhase.listening);
    }
    _linger.drop();
    _meters();
    _send(const VoiceListen());
    Microphone found;
    try {
      found = await _audio.hear(
        (bytes) => _capture(take, bytes),
        lost: (fault) {
          if (take == _take) _microphoneLost(fault);
        },
      );
    } on Object {
      found = const MicrophoneFailed('bridge');
    }
    if (take != _take) return;
    switch (found) {
      case MicrophoneOpen():
        _ring();
      case MicrophoneRefused():
        _refused();
      case MicrophoneFailed(:final fault):
        _failed(fault);
    }
  }

  void _ring() {
    if (_rang) return;
    _rang = true;
    if (playing || answering) return;
    if (_live) _ringing = _now() + toneLength(readyTone) + _soundIsLate;
    _audio.chime(readyTone, over: () => _ringing = 0);
  }

  void _refused() {
    microphoneDenied = true;
    if (_live) {
      _stopHearing();
      _send(const VoiceMute(why: VoiceMuteWhy.refused));
      if (phase != TalkPhase.listening) {
        notifyListeners();
        return;
      }
    } else {
      _cancel();
    }
    _enter(TalkPhase.denied);
  }

  void _failed(String fault) {
    microphoneFailed = true;
    if (_live) {
      _stopHearing();
      _send(VoiceMute(fault: fault));
    } else {
      _cancel();
    }
    if (phase == TalkPhase.listening) {
      _enter(TalkPhase.ready);
    } else {
      notifyListeners();
    }
  }

  void _microphoneLost(String? fault) {
    if (fault == null || !_live) return mute(VoiceMuteWhy.ended);
    if (fault == 'interrupted') return mute(VoiceMuteWhy.interrupted);
    _failed(fault);
  }

  void openMicrophone() {
    if (microphoneDenied) {
      microphoneDenied = false;
      if (phase == TalkPhase.denied) phase = TalkPhase.ready;
    }
    unawaited(speak());
  }

  String _limit(String value, int max) {
    if (value.length <= max) return value;
    return value.substring(
      0,
      (value.codeUnitAt(max - 1) & 0xfc00) == 0xd800 ? max - 1 : max,
    );
  }

  void type(String question) {
    final words = _limit(question.trim(), 2000);
    if (!canType || words.isEmpty) return;
    if (_live && (answering || playing)) _cancel(listening: true);
    _asked(words);
    _send(VoiceText(text: words));
  }

  void _asked(String words) {
    _linger.drop();
    acted = null;
    _wonder();
    deeds?.heardMore();
    _answeredTurn = false;
    _mayPlayTail = false;
    lines.add((reader: true, text: words, stopped: false));
    _enter(TalkPhase.thinking);
  }

  void _spoke(int turn, int answer) {
    if (!_live || !_holding) return;
    _works(on: false);
    if (answer > _stopped) _stopped = answer;
    _talkedOver = playing || _partial;
    _hush();
    _wonder();
    _turn = turn;
    hearing = '';
    _starts
      ..removeWhere((earlier, _) => earlier < turn - 1)
      ..[turn] = lines.length;
    _enter(_microphone ? TalkPhase.listening : TalkPhase.thinking);
  }

  void _heardLive(
    String text,
    int turn, {
    required bool done,
    bool cut = false,
  }) {
    if (!_holding) return;
    missed = false;
    final current = turn == _turn;
    if (!done) {
      if (!current) return;
      hearing = _limit(hearing + text, 2000);
      _talkedOver = false;
      notifyListeners();
      return;
    }
    final words = _limit(text, 2000).trim();
    final start = (_starts.remove(turn) ?? lines.length).clamp(0, lines.length);
    final answered = playing || lines.length > start;
    if (words.isNotEmpty) {
      final shown = cut ? '' : words;
      lines.insert(start, (reader: true, text: shown, stopped: false));
      _starts.updateAll((later, at) => later > turn ? at + 1 : at);
    }
    if (!current) {
      notifyListeners();
      return;
    }
    hearing = '';
    _talkedOver = false;
    if (words.isNotEmpty) {
      acted = null;
      deeds?.heardMore();
    }
    if (answered) {
      notifyListeners();
    } else if (words.isEmpty) {
      _rest();
    } else {
      _enter(TalkPhase.thinking);
    }
  }

  void _begins(int? answer) {
    if (!_live || answer == null || answer <= _saying) return;
    _saying = answer;
    _answeredTurn = _partial = false;
    _quoted.clear();
  }

  void _wonder() {
    _work = ThinkingLog();
    thinking = Thinking.none;
  }

  void _follows(void Function() add) {
    if (_stopping > 0 || !sharesWork) return;
    add();
    thinking = _work.read(ThinkingState.working);
    notifyListeners();
  }

  void _works({required bool on, int? at}) {
    working = on;
    chapter = on ? at ?? chapter : null;
  }

  void _worked(VoiceWorking now) {
    if (_stopping > 0) return;
    _quality?.rests();
    final done = working && !now.on;
    _works(on: now.on, at: now.chapter);
    if (done && !playing && _linger.phase != LivePhase.speaking) {
      _linger.keep(LivePhase.thinking, _handOver, _publish);
    }
    notifyListeners();
  }

  void _shown(String frame) {
    if (_stopping > 0) return;
    final event = StageEvent.fromJson(jsonDecode(frame) as Json);
    if (event.source == StageSource.quoted && event.place != null) {
      _quoted.add(event);
    }
    _shows.add(event);
  }

  bool _late(int? answer) =>
      _stopping > 0 || (answer ?? _stopped + 1) <= _stopped;

  void _play(Uint8List pcm) {
    final canPlay = _live
        ? _holding
        : answering || (phase == TalkPhase.ready && _mayPlayTail);
    if (!spoken || !canPlay || pcm.length < 2 || pcm.length.isOdd) return;
    if (_numbered && _late(_sounding)) return;
    playing = true;
    _quality?.sounds(_sounding, _now());
    if (_live) {
      _begins(_sounding);
      if (_linger.phase == LivePhase.thinking) _linger.drop();
      _clock.add(_sounding, pcm, _now());
      _meters();
    }
    _enter(TalkPhase.answering);
    final output = ++_output;
    _audio.play(pcm, () {
      if (output != _output || !playing) return;
      playing = false;
      _clock.stop(_now());
      if (!_partial && _answeredTurn && answering) {
        _mayPlayTail = true;
        _finished();
      } else if (answering) {
        _quality?.runsOut(_sounding);
        if (working && !_partial) {
          _linger.keep(LivePhase.speaking, _pause, _publish);
        }
        _enter(TalkPhase.answering);
      } else {
        notifyListeners();
      }
    });
  }

  void _receive(Object frame) {
    if (frame is List<int>) {
      _play(frame is Uint8List ? frame : Uint8List.fromList(frame));
      return;
    }
    if (frame is! String) return;
    switch (decodeVoice(frame)) {
      case null:
        return;
      case VoiceConnected(
        :final numbered,
        :final actions,
        :final live,
        saves: final keeps,
        :final thinks,
        :final pages,
        :final speaksFirst,
      ):
        _quality?.connects(_now());
        _numbered = numbered == true;
        _live = _numbered && live == true;
        saves = keeps == true;
        sharesWork = _live && watchesWork && thinks == true;
        _followsNote = pages == true;
        _again = false;
        _readerStarts = purpose != null && speaksFirst != true;
        _offered = {...?actions};
        if (_at case final at?) {
          deeds?.attach(_send, (
            href: at.href,
            offset: at.offset,
          ), quiet: () => quiet(VoiceMuteWhy.reading));
        }
        if (!_live) _ring();
        _turned();
        if (phase == TalkPhase.connecting) _enter(TalkPhase.ready);
      case VoiceDenied(:final code):
        refusal = code;
        _lost(denied: true);
      case VoiceDropped(:final code)
          when code == 'permission_denied' || code == 'sign_in_required':
        refusal = code;
        _lost(denied: true);
      case VoiceDropped(:final code):
        dropCode = code;
        _lost();
      case VoiceEnded(reason: 'finished' || 'reading', :final place)
          when finished != null:
        finished!(place);
      case VoiceEnded():
        _lost();
      case VoiceMissed():
        if (!_live || !_microphone || phase != TalkPhase.listening) return;
        missed = true;
        notifyListeners();
      case VoiceStopped(:final answer):
        if (_stopping > 0) _stopping--;
        if (answer > _stopped) _stopped = answer;
      case VoiceSpeaking(:final answer):
        _sounding = answer;
      case final VoiceAction asked when asked.id != null:
        unawaited(deeds?.perform(asked, wanted: _stopping == 0));
      case VoiceAction(:final action):
        if (_stopping == 0) unawaited(_act(action));
      case final VoiceQuestion question:
        deeds?.asked(question);
      case final VoiceUnclear message:
        deeds?.unclear(message);
      case final VoiceOutcome outcome:
        deeds?.became(outcome);
      case VoiceShow():
        _shown(frame);
      case final VoiceWrote wrote:
        _paint(wrote);
      case final VoiceWorking now:
        _worked(now);
      case VoiceThinking(:final text, :final source):
        _follows(
          () => _work.thought(
            text,
            summary: source == VoiceThinkingSource.summary,
            at: _now(),
          ),
        );
      case VoiceStep(:final call):
        _follows(() => _work.step(call.toJson()));
      case VoiceCard(:final card):
        if (_stopping > 0) return;
        suggestion = HelperSuggestion.read(card.toJson()) ?? suggestion;
        notifyListeners();
      case VoiceSaved(thread: final chat):
        thread = chat;
        notifyListeners();
      case VoiceSpeech(:final turn, :final answer):
        _spoke(turn, answer);
      case VoiceHeard(:final text, final_: final done, :final turn, :final cut):
        if (_live) {
          _heardLive(text, turn ?? _turn, done: done, cut: cut == true);
        } else if (_stopping == 0) {
          _heard(text, done: done);
        }
      case VoiceAnswer(:final text, final_: final done, :final answer):
        if (_late(answer)) return;
        _begins(answer);
        _answered(text, done: done);
    }
  }

  Future<void> _act(String action) async {
    final carryOut = actions[action];
    if (carryOut == null || !_offered.contains(action)) return;
    final mine = _session;
    var done = false;
    try {
      done = await carryOut();
    } on Object catch (_) {}
    if (mine != _session) return;
    acted = (action: action, done: done);
    notifyListeners();
  }

  void _heard(String text, {required bool done}) {
    if (phase != TalkPhase.listening) return;
    if (!done) {
      hearing = _limit(hearing + text, 2000);
      notifyListeners();
      return;
    }
    _stopHearing();
    final words = _limit(text, 2000).trim();
    if (words.isEmpty) {
      _noAnswer = false;
      _enter(TalkPhase.timedOut);
    } else {
      _asked(words);
    }
  }

  void _answered(String text, {required bool done}) {
    if (!answering && !(_live && _holding)) return;
    if (!_partial && _unheard) lines.removeLast();
    final before = _partial ? lines.removeLast().text : '';
    final words = done && _partial ? before : before + text;
    lines.add((reader: false, text: _limit(words, 4000), stopped: false));
    _partial = !done;
    if (done) {
      _answeredTurn = true;
      _mayPlayTail = spoken;
      _finishedAt = _now();
    }
    if (done && !playing) {
      _finished();
    } else {
      _enter(TalkPhase.answering);
    }
  }

  bool get _unheard =>
      lines.isNotEmpty && !lines.last.reader && lines.last.text.isEmpty;

  int get _moved => switch (_audio) {
    final SoundRoutes routes => routes.moves,
    _ => 0,
  };

  void _disconnect({bool keepsPhone = false}) {
    _session++;
    if (_quality case final quality?) {
      measured?.call(quality, _moved - _moves);
      _quality = null;
    }
    _timer?.cancel();
    deeds?.detach();
    _wire?.close();
    _wire = null;
    _cancel(keepsPhone: keepsPhone);
  }

  void end() => unawaited(_end());

  Future<void> hangUp() => _end(_wire == null ? null : hangUpTone);

  Future<void> _end([Uint8List? last]) async {
    if (phase == TalkPhase.ended) return;
    if (_partial || playing) _report(heard.at);
    _send(const VoiceEnd());
    _disconnect(keepsPhone: last != null);
    _at = null;
    _begunAt = false;
    lines.clear();
    final quiet = _audio.release(last);
    phase = TalkPhase.ended;
    _live = _again = false;
    _works(on: false);
    _still();
    _publish();
    await quiet;
  }

  @override
  void dispose() {
    note = null;
    end();
    unawaited(_shows.close());
    _state.dispose();
    super.dispose();
  }
}
