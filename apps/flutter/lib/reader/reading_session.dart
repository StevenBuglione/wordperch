import 'dart:async';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/edition.dart';
import '../data/progress.dart';
import '../data/reading_settings.dart';
import '../data/reading_journal.dart';
import '../domain/text_anchor.dart';
import '../features/reader/reading_controller.dart';

class ReadingSession extends ChangeNotifier {
  ReadingSession._(this.editions, this.edition, this.journal, this.look) {
    _refreshLook();
  }
  final ReadingSettings look;
  final Editions editions;
  final Edition edition;
  final ReadingJournal journal;
  final prefs = ReaderPreferences();
  int section = 0, offset = 0, wpm = 300;
  bool focus = false, changed = false, _closed = false;
  String text = '';
  String get href => edition.chapters[section];
  List<RegExpMatch> _words = [];
  Timer? _timer, _pulse;
  int _word = 0;
  int get _next => (_word + look.words).clamp(0, _words.length);
  String get word => _words.isEmpty
      ? ''
      : _words.sublist(_word, _next).map((m) => m[0]).join(' ');
  bool get playing => _timer != null;
  double get fraction => text.isEmpty ? 0 : offset / text.length;

  static Future<ReadingSession> open(
    Api api,
    String reader,
    String id,
    String? target,
  ) async {
    final editions = Editions(api);
    final edition = await editions.prepare(id);
    if (edition.chapters.isEmpty) throw const ApiFailure(422, 'no_text');
    final progress = Progress(api, edition.id, reader);
    final place = await progress.current();
    final r = ReadingSession._(
      editions,
      edition,
      ReadingJournal(progress, place),
      await ReadingSettings.open(id),
    );
    try {
      final section = edition.chapters.indexOf(
        target ?? place?.href ?? edition.chapters.first,
      );
      if (section < 0) throw const ApiFailure(409, 'edition_changed');
      await r.load(section, target == null ? place?.offset ?? 0 : 0);
      r.changed = target != null;
      r._pulse = Timer.periodic(
        const Duration(seconds: 2),
        (_) => r.journal.step(),
      );
      return r;
    } catch (_) {
      r.dispose();
      rethrow;
    }
  }

  int _load = 0;
  Future<void> load(int chapter, int at) async {
    pause();
    if (chapter < 0 || chapter >= edition.chapters.length) return;
    final generation = ++_load;
    final source = await editions.chapter(edition, edition.chapters[chapter]);
    if (_closed || generation != _load) return;
    if (at < 0) at = source.length;
    if (!validOffsets(source, at, at)) {
      throw const ApiFailure(409, 'invalid_anchor');
    }
    text = source;
    section = chapter;
    _words = RegExp(r'\S+').allMatches(text).toList();
    seek(at);
  }

  void seek(int at) {
    pause();
    if (!validOffsets(text, at, at)) return;
    offset = at;
    final index = _words.indexWhere((w) => w.end > at);
    _word = index < 0 ? (_words.length - 1).clamp(0, _words.length) : index;
    changed = true;
    notifyListeners();
  }

  void pace(int next) {
    wpm = next.clamp(150, look.top);
    look.set("focusWpm", wpm.toString());
    notifyListeners();
  }

  void _refreshLook() {
    wpm = look.speed;
    prefs.font = ((look.scale - 1) * 10).round().clamp(-2, 5);
  }

  void adjust(String key, String value) {
    look.set(key, value);
    _refreshLook();
    notifyListeners();
  }

  void defaults({bool promote = false}) {
    look.reset(promote: promote);
    _refreshLook();
    notifyListeners();
  }

  void mode(bool next) {
    pause();
    focus = next;
    notifyListeners();
  }

  void sentence(int sign) {
    final stop = RegExp(r'''[.!?…]["’”']?$''');
    for (var i = _word + sign; i >= 0 && i < _words.length; i += sign) {
      if (i == 0 || stop.hasMatch(_words[i - 1][0]!)) {
        seek(_words[i].start);
        return;
      }
    }
    seek(sign < 0 ? 0 : text.length);
  }

  void pause() {
    if (!playing) return;
    _timer!.cancel();
    _timer = null;
    notifyListeners();
  }

  void toggle() {
    if (playing) {
      pause();
      return;
    }
    if (!focus || _words.isEmpty) return;
    if (offset == text.length) seek(0);
    _schedule();
    notifyListeners();
  }

  void _schedule() {
    final next = _next;
    final delay = look.linger && RegExp(r'[.,;:!?…]$').hasMatch(word) ? .45 : 0;
    _timer = Timer(
      Duration(milliseconds: (60000 * (next - _word + delay) / wpm).round()),
      () {
        final end = next < _words.length ? _words[next].start : text.length;
        unawaited(journal.observe(href, text, offset, end));
        offset = end;
        changed = true;
        if (next < _words.length) {
          _word = next;
          _schedule();
        } else {
          _timer = null;
        }
        notifyListeners();
      },
    );
  }

  Future<bool> save() async {
    if (!changed) return true;
    final place = (href: href, offset: offset);
    final ok = await journal.save(place);
    if (ok && place == (href: href, offset: offset)) changed = false;
    return ok;
  }

  Future<void> useRemote() async {
    final place = journal.remote;
    final chapter = place == null ? 0 : edition.chapters.indexOf(place.href);
    if (chapter < 0) throw const ApiFailure(409, 'edition_changed');
    await load(chapter, place?.offset ?? 0);
    journal.acceptRevision();
    changed = false;
  }

  @override
  void dispose() {
    _closed = true;
    _pulse?.cancel();
    _timer?.cancel();
    prefs.dispose();
    unawaited(journal.close());
    super.dispose();
  }
}
