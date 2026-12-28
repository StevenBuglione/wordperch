import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/api/models.g.dart';
import '../../data/audiobooks.dart';
import '../../data/catalog.dart';
import '../../data/plays_here.dart';
import '../../data/reading_settings.dart';
import '../../data/recorded_details.dart';
import '../../domain/narration.dart';
import '../../domain/recording.dart';
import '../../speech/music_output.dart';
import '../../speech/native_music.dart'
    if (dart.library.js_interop) '../../speech/web_music.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../music/desk.dart' show MusicChapter;
import '../music/reading_music.dart';
import '../music/scored_book.dart';
import '../now_playing.dart';
import '../voice/sound_floor.dart';
import 'heard_book.dart';
import 'recorded_facts.dart';
import 'recorded_outside.dart';

typedef HeardRest = ({int choice, DateTime at});

class RecordedBook extends ChangeNotifier
    with HeardBook, RecordedFacts, ScoredBook
    implements Speaks {
  RecordedBook(
    this.shelf,
    this.book,
    this.look, {
    MusicOutput? output,
    EarlierPlace? earlier,
    this.shelved,
  }) : output = output ?? makeMusicOutput(),
       recording = recordingOf(book),
       _journal = AudiobookJournal(
         shelf,
         book.audiobook.id,
         book.version,
         book.audiobook.place,
         earlier: earlier,
       ) {
    this.output
      ..onSignal = _signal
      ..onPlace = _place
      ..onSeek = _seekTo;
    _journal.finishes = _atEnd;
    _open(switch (earlier) {
      final left? => left.place,
      null => AudiobookJournal.placed(book.audiobook.place),
    });
    _life = AppLifecycleListener(onResume: () => unawaited(_look()));
    unheardFormats.addListener(_notify);
  }

  static Future<RecordedBook> open(
    AudiobookShelf shelf,
    String id,
    ReadingSettings look, {
    MusicOutput? output,
    CatalogBook? shelved,
  }) async {
    final details = await shelf.details(id);
    return RecordedBook(
      shelf,
      details,
      look,
      output: output,
      earlier: await shelf.earlier(details),
      shelved: shelved,
    );
  }

  static const recordedRates = [.8, 1.0, 1.2, 1.5, 1.8, 2.0, 2.5, 3.0];
  static const saveEvery = Duration(seconds: 30);
  static const slow = Duration(milliseconds: 1200);
  static const lookAgain = Duration(seconds: 2);
  static const patience = Duration(minutes: 3);
  static const _updated = ApiFailure(409, 'audiobook_changed');
  static const _unplayable = ApiFailure(415, 'audio_unplayable');
  static const _landing = Duration(seconds: 3);

  final AudiobookShelf shelf;
  @override
  final ReadingSettings look;
  @override
  final CatalogBook? shelved;
  final MusicOutput output;
  final AudiobookJournal _journal;
  late final AppLifecycleListener _life;
  @override
  AudiobookDetails book;
  @override
  Recording recording;
  @override
  RecordedPlace get here => _at;
  late RecordedPlace _at;
  RecordedPlace? _kept, _left;
  int? _loaded, _loading, _aim;
  int _turn = 0, _moves = 0;
  bool _on = false, _ended = false, _interrupted = false, _closed = false;
  Timer? _slow, _landed, _stop, _timer, _saving;
  HeardRest? _rests;
  void Function(HeardRest? rest)? afterwards;
  void Function(bool over)? finished;
  late final _outside = RecordedOutside(this, output);

  bool _atEnd(RecordedPlace place) => recording.leftFrom(place) == 0;

  void _open(RecordedPlace? saved) {
    _at = _kept = saved == null ? Recording.beginning : recording.fitted(saved);
    _ended = saved != null && recording.leftFrom(_at) == 0;
  }

  @override
  Future<Uint8List?> cover(int size) async =>
      audiobook.cover ? shelf.cover(id, size) : null;
  @override
  bool get playing => _on;
  @override
  bool get canPause => _on;
  @override
  bool preparing = false;
  @override
  bool renewing = false;
  bool _tried = false;
  Retold? errorSaid;
  @override
  String? get error => errorSaid?.call(shownWords);
  @override
  ReadingMusic? music;
  @override
  final speaking = ValueNotifier(false);
  @override
  String get musicEdition => id;
  @override
  List<MusicChapter> get musicChapters => [
    for (final (i, chapter) in recording.chapters.indexed)
      (href: RecordedDetails.hrefOf(i), title: chapter.title),
  ];
  @override
  String get href => RecordedDetails.hrefOf(chapterHere ?? 0);
  @override
  bool get showsItself => _outside.shows;

  @override
  Object get stretch => (_journal.version, chapterHere, chapterEnd);
  @override
  Object get moment => (chapterHere, _moves, preparing);

  @override
  HeardMoves get moves => HeardMoves.seconds;
  @override
  int get aheadBy => 30;
  @override
  void skip(int sign) => jump((sign < 0 ? -backBy : aheadBy).toDouble());
  @override
  void jump(double seconds) =>
      _go(recording.moved(_at, (seconds * 1000).round()));
  @override
  void seek(double share) {
    final index = chapterHere;
    if (index == null) return;
    if (recording.within(index, share) case final place?) _go(place);
  }

  @override
  Future<void> goToChapter(int index) async {
    final chapter = recording.chapters.elementAtOrNull(index);
    if (chapter != null) _go((part: chapter.part, at: chapter.start));
  }

  @override
  Future<void> startAgain() async {
    if (_closed || refusal != null) return;
    _journal
      ..settle()
      ..begin();
    _kept = null;
    _go(Recording.beginning);
  }

  void _go(RecordedPlace place) {
    if (_closed || refusal != null) return;
    _ended = false;
    errorSaid = null;
    _moves++;
    _at = place;
    if (_loaded == place.part) {
      _send();
    } else if (_loading != place.part) {
      _drop();
      if (_on) unawaited(_begin());
    }
    _watchEnd();
    unawaited(_keep());
    _notify();
  }

  void _send() {
    _aim = _at.at;
    _landed?.cancel();
    _landed = Timer(_landing, () => _aim = null);
    output.seek(_at.at / 1000);
  }

  void _drop() {
    _turn++;
    if (_loaded != null || _loading != null) output.clear();
    _loaded = _loading = _aim = null;
  }

  @override
  void toggle() {
    if (_on) {
      pause();
      return;
    }
    if (_closed || refusal != null) return;
    SoundFloor.shared.take(this);
    if (_ended) {
      _ended = false;
      _moves++;
      _at = Recording.beginning;
      _drop();
      _journal.begin();
      unawaited(_keep());
      finished?.call(false);
    }
    _interrupted = false;
    errorSaid = null;
    _on = speaking.value = true;
    _saving ??= Timer.periodic(saveEvery, (_) => unawaited(_keep()));
    _await();
    if (_loaded == _at.part) {
      output.play();
    } else if (_loading == null) {
      unawaited(_begin());
    }
    _watchEnd();
    _notify();
  }

  @override
  void pause() {
    if (!_on) return;
    _rest();
    unawaited(_keep());
    _notify();
  }

  void _rest() {
    _on = _interrupted = renewing = _tried = speaking.value = false;
    _saving?.cancel();
    _saving = null;
    _stop?.cancel();
    _still();
    if (_loaded != null) output.pause();
  }

  Future<void> _begin() async {
    final turn = ++_turn, part = _at.part;
    _loaded = _aim = null;
    _loading = part;
    _await();
    try {
      final ready = await output.load(shelf.sound(id, part, _journal.version));
      if (turn != _turn || _closed) return;
      _loading = null;
      if (!ready) return await _settle(_unplayable);
    } on ApiFailure catch (failure) {
      if (turn != _turn || _closed) return;
      _loading = null;
      if (failure.code == 'music_changed') {
        return _reload(otherwise: () => unawaited(_settle(_unplayable)));
      }
      return failure.code == _updated.code
          ? await _settle(failure)
          : _fail(failure);
    }
    _loaded = part;
    renewing = false;
    output
      ..volume(1)
      ..rate(rate);
    if (_at.at > 0) _send();
    if (_on) output.play();
    _watchEnd();
    _notify();
  }

  void _fail(ApiFailure failure) {
    _drop();
    _rest();
    errorSaid = (_) => humanError(failure);
    unawaited(_keep());
    _notify();
  }

  Future<ApiFailure?> _refusal(int part) async {
    try {
      await shelf.part(id, part, 0, 1);
      return null;
    } on ApiFailure catch (failure) {
      return failure;
    }
  }

  Future<void> _settle(ApiFailure failure) async {
    _drop();
    final turn = _turn, part = _at.part;
    var waited = false;
    for (var left = patience; left > Duration.zero; left -= lookAgain) {
      final refusal = await _refusal(part);
      if (turn != _turn || _closed) return;
      final updated = refusal?.code == _updated.code;
      final away = refusal?.unavailable ?? false;
      if (!updated && !waited) {
        if (away) return _fail(refusal!);
        if (refusal != null || _tried) return _fail(failure);
      }
      if (!updated && !away) {
        _tried = true;
        return _reload(otherwise: _again);
      }
      if (!_on) return;
      waited = true;
      if (!renewing) {
        renewing = true;
        _notify();
      }
      await Future<void>.delayed(lookAgain);
      if (turn != _turn || _closed || !_on) return;
    }
    _fail(_updated);
  }

  Future<void> _broke() async {
    if (_loaded == null) return;
    _drop();
    final turn = _turn;
    await _reload(
      otherwise: () {
        if (turn == _turn) unawaited(_settle(_unplayable));
      },
    );
  }

  void _await() {
    _slow?.cancel();
    if (!_on) return;
    _slow = Timer(slow, () {
      preparing = true;
      _notify();
    });
  }

  void _still() {
    _slow?.cancel();
    preparing = false;
  }

  void _place(double seconds, double? length) {
    final part = _loaded;
    if (part == null || _closed) return;
    final learned =
        length != null && recording.learn(part, (length * 1000).round());
    final at = (seconds * 1000).round();
    final aim = _aim;
    if (aim != null) {
      if ((at - aim).abs() > _landing.inMilliseconds) {
        if (learned) _notify();
        return;
      }
      _aim = null;
    }
    if (at == _at.at) {
      if (learned) _notify();
      return;
    }
    _tried = false;
    final before = (chapterHere, _at.at ~/ 1000, preparing);
    _at = (part: part, at: at);
    if (_on) {
      _still();
      _await();
    }
    final passed = before.$1;
    if (_on && sleep == -1 && passed != null && passed != chapterHere) {
      _restAfter(passed);
      return;
    }
    _watchEnd();
    if (learned || before != (chapterHere, at ~/ 1000, preparing)) _notify();
  }

  void _watchEnd() {
    _stop?.cancel();
    final index = chapterHere, end = chapterEnd;
    if (!_on || sleep != -1 || index == null || end == null) return;
    final left = ((end - _at.at) / rate).round();
    if (left > slow.inMilliseconds || _loaded == null) return;
    _stop = Timer(
      Duration(milliseconds: left < 0 ? 0 : left),
      () => _restAfter(index),
    );
  }

  void _restAfter(int index) {
    setTimer(0);
    final next = recording.chapters.elementAtOrNull(index + 1);
    if (next == null) {
      _finish(goesOn: false);
      return;
    }
    _rest();
    _go((part: next.part, at: next.start));
  }

  void _finish({bool goesOn = true}) {
    final rest = _rests;
    _rest();
    setTimer(0);
    _ended = true;
    _at = (part: _at.part, at: recording.lengths[_at.part] ?? _at.at);
    unawaited(_keep());
    _notify();
    finished?.call(true);
    if (goesOn) afterwards?.call(rest);
  }

  void _over() {
    final part = _loaded;
    if (!_on || part == null) return;
    final last = recording.lastIn(part);
    if (sleep == -1 && last != null) {
      _restAfter(last);
    } else if (part + 1 < recording.lengths.length) {
      _at = (part: part + 1, at: 0);
      unawaited(_begin());
      unawaited(_keep());
      _notify();
    } else {
      _finish();
    }
  }

  void _signal(MusicSignal signal) {
    if (_closed) return;
    switch (signal) {
      case MusicSignal.ended:
        _over();
      case MusicSignal.failed:
        unawaited(_broke());
      case MusicSignal.interrupted:
        if (!_on) return;
        pause();
        _interrupted = true;
      case MusicSignal.resumed:
        if (_interrupted) toggle();
      case MusicSignal.unplugged:
        pause();
      case MusicSignal.pause || MusicSignal.lost:
        _answer(plays: false);
      case MusicSignal.play:
        _answer(plays: true);
      case MusicSignal.toggle:
        _answer(plays: !_on);
      case MusicSignal.back:
        skip(-1);
      case MusicSignal.ahead:
        skip(1);
      case MusicSignal.next || MusicSignal.waiting || MusicSignal.sounding:
        return;
    }
  }

  void _seekTo(double seconds) {
    final whole = timeAt()?.whole.inMilliseconds ?? 0;
    if (whole > 0) seek((seconds * 1000 * rate / whole).clamp(0, 1));
  }

  void _answer({required bool plays}) {
    if (plays) {
      music?.carryOn();
      if (!_on) toggle();
    } else {
      music?.rest();
      pause();
    }
  }

  @override
  double get rate => switch (look.recordedRate) {
    final kept? when recordedRates.contains(kept) => kept,
    _ => 1,
  };
  @override
  List<double> get rates => recordedRates;
  @override
  void chooseRate(double next) {
    if (!recordedRates.contains(next)) return;
    look.setRecordedRate(next);
    if (_loaded != null) output.rate(next);
    _watchEnd();
    _notify();
  }

  @override
  int sleep = 0;
  @override
  List<int> get timers => [
    for (final choice in listenTimers)
      if (choice != -1 || chapterHere != null) choice,
  ];
  @override
  void setTimer(int choice) {
    if (!timers.contains(choice)) return;
    _restAt(
      choice > 0
          ? (choice: choice, at: DateTime.now().add(Duration(minutes: choice)))
          : null,
    );
    sleep = choice;
    _watchEnd();
    _notify();
  }

  void _restAt(HeardRest? rest) {
    _timer?.cancel();
    _rests = rest;
    if (rest == null) return;
    sleep = rest.choice;
    _timer = Timer(rest.at.difference(DateTime.now()), () {
      sleep = 0;
      _rests = null;
      pause();
      _notify();
    });
  }

  void restLike(HeardRest? rest) {
    if (rest == null) return;
    _restAt(rest);
    _notify();
  }

  @override
  HeardElsewhere? get elsewhere => switch (_journal.ahead) {
    final there? => (
      begun: _journal.begun,
      device: there.savedBy,
      at: there.savedAt == 0
          ? null
          : DateTime.fromMillisecondsSinceEpoch(there.savedAt * 1000),
      chapter: recording.chapterAt(AudiobookJournal.at(there)),
      gone: switch (there.heardMs) {
        final heard? => Duration(milliseconds: heard),
        null => null,
      },
    ),
    null => null,
  };

  @override
  Future<void> goThere() async {
    if (_journal.ahead == null) return;
    try {
      final now = await shelf.details(id);
      if (_closed) return;
      final left = now.version == _journal.version ? _at : null;
      _take(now);
      _return();
      _left = left;
      await shelf.leaveEarlier(id, audiobook.place);
    } on ApiFailure catch (failure) {
      if (_closed) return;
      errorSaid = (_) => humanError(failure);
    }
    _notify();
  }

  @override
  Future<void> goBack() async {
    final left = _left;
    if (left == null) return;
    _left = null;
    _go(left);
    await _keep();
  }

  @override
  void stayHere() {
    if (_journal.ahead == null) return;
    _journal.settle();
    _kept = null;
    unawaited(_keep());
    _notify();
  }

  void _take(AudiobookDetails now) {
    book = now;
    recording = recordingOf(now);
    _left = null;
    _journal.version = now.version;
  }

  void _return() {
    final saved = audiobook.place;
    _journal.settle(at: saved?.revision ?? 0);
    _open(AudiobookJournal.placed(saved));
    _moves++;
    _again();
  }

  void _again() {
    _drop();
    if (refusal != null) _rest();
    if (_on) unawaited(_begin());
  }

  Future<void> _reload({VoidCallback? otherwise}) async {
    final AudiobookDetails next;
    try {
      next = await shelf.details(id);
    } on ApiFailure catch (failure) {
      if (!_closed && otherwise != null) _fail(failure);
      return;
    }
    if (_closed) return;
    if (next.version == _journal.version) {
      otherwise?.call();
      return;
    }
    final now = sameFile(book.parts, _at.part, next.parts);
    final stays = now == _at.part && _loaded != null;
    _take(next);
    if (now == null) {
      _return();
    } else {
      _at = (part: now, at: _at.at);
      final saved = audiobook.place;
      if (!_journal.meet(saved, _at)) {
        _journal.settle(at: saved?.revision ?? 0);
      }
      _kept = null;
      if (!stays) _again();
      unawaited(_keep());
    }
    _notify();
  }

  Future<void> renew() async {
    final AudiobookDetails now;
    try {
      now = await shelf.details(id);
    } on ApiFailure catch (_) {
      return;
    }
    if (_closed || now.version != _journal.version) return;
    final lengths = recording.lengths;
    book = now;
    recording = recordingOf(now);
    for (final (part, length) in lengths.indexed) {
      if (length != null) recording.learn(part, length);
    }
    _watchEnd();
    _notify();
  }

  Future<void> _look() async {
    if (_on || refusal != null || _journal.ahead != null) return;
    try {
      final there = await shelf.place(audiobook.id);
      if (!_closed && !_on && _journal.meet(there, _at)) _notify();
    } on ApiFailure catch (_) {}
  }

  @override
  Future<bool> save() async {
    if (refusal != null) return true;
    if (_journal.ahead != null) return false;
    final here = _at;
    if (here == _kept) return true;
    try {
      final kept = await _journal.save(here);
      if (kept) {
        _kept = here;
      } else {
        _notify();
      }
      return kept;
    } on ApiFailure catch (failure) {
      if (failure.code != 'audiobook_changed') rethrow;
      if (!_closed) await _reload();
      return elsewhere == null;
    }
  }

  Future<void> _keep() async {
    try {
      await save();
    } on ApiFailure catch (_) {}
  }

  @override
  bool get sounding => _on;
  @override
  bool get canCarryOn => !_closed && !_on && refusal == null;
  @override
  void giveWay() => pause();
  @override
  void carryOn() {
    if (canCarryOn) toggle();
  }

  void showOutside(NowPlaying Function() surface, OutsideWords words) =>
      _outside.open(surface, words);

  void _notify() {
    if (_closed) return;
    notifyListeners();
    _outside.update();
  }

  @override
  void dispose() {
    _rest();
    unawaited(_keep());
    _closed = true;
    unheardFormats.removeListener(_notify);
    music?.dispose();
    SoundFloor.shared.leave(this);
    _timer?.cancel();
    _landed?.cancel();
    _outside.dispose();
    _life.dispose();
    output.dispose();
    speaking.dispose();
    super.dispose();
  }
}
