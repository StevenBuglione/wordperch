import 'package:flutter/foundation.dart';

import '../../data/edition.dart';
import '../../data/remote.dart';
import '../../data/word_lookup.dart';
import '../../domain/narration.dart';
import '../../domain/text_anchor.dart';
import '../library_session.dart';
import '../tv/pause/people.dart';

typedef TvLines = ({
  String book,
  String edition,
  String href,
  String text,
  ReadRange now,
  ReadRange? before,
  ReadRange? after,
});

bool _aName(String word) => word.length > 1 && word[0] != word[0].toLowerCase();

PersonMet? personNamed(List<PersonMet> met, String word) {
  final said = word.replaceFirst(RegExp(r"['’]s$"), '');
  if (!_aName(said)) return null;
  return met
      .where((one) => one.name.split(RegExp(r'\s+')).contains(said))
      .firstOrNull;
}

extension TvLinesWords on TvLines {
  String get said => text.substring(now.start, now.end);
  String part(ReadRange? range) => range == null
      ? ''
      : text
            .substring(range.start, range.end)
            .trim()
            .replaceAll(RegExp(r'\s+'), ' ');
  PickedWord? wordAt(int offset) => offset >= now.end
      ? null
      : PickedWord.from(text, (start: offset, end: offset + 1));
}

class TvPassage extends ChangeNotifier {
  TvPassage(this.session);
  final LibrarySession session;
  late final _editions = Editions(session.api);
  String? _book, _href;
  Edition? _edition;
  NarrationTrack? _track;
  RemoteNow? _now;
  PeopleSoFar? _people;
  TvLines? _lines, _held;
  bool _closed = false, _asking = false;

  TvLines? get lines => _held ?? _lines;
  List<PersonMet> get met => _people?.met ?? const [];

  static const _patience = Duration(seconds: 1);

  Future<PersonMet?> person(String word) async {
    final met = personNamed(this.met, word), at = _now?.offset, href = _href;
    if (met != null || !_aName(word) || at == null || href == null) return met;
    await _people
        ?.look(href, at, again: true)
        .timeout(_patience, onTimeout: () {});
    return personNamed(this.met, word);
  }

  void hold() => _held = _lines;

  void goOn() {
    _held = null;
    if (!_closed) notifyListeners();
  }

  void follow(RemoteNow? now) {
    _now = now;
    final book = now != null && now.reading ? now.book.id : null;
    if (book != _book) {
      _book = book;
      _href = null;
      _edition = null;
      _track = null;
      _lines = null;
      _people?.dispose();
      _people = book == null ? null : PeopleSoFar(session.peopleIn(now!.book));
    }
    final href = now?.href, offset = now?.offset;
    if (book == null || href == null || offset == null) return;
    if (href != _href) {
      _track = null;
      _lines = null;
      _ask().ignore();
      return;
    }
    _place(offset);
  }

  void _place(int offset) {
    final page = _now;
    if (page?.mode == 'pages') return _page(page!);
    final track = _track, edition = _edition, book = _book, href = _href;
    if (track == null || edition == null || book == null || href == null) {
      return;
    }
    final all = track.sentences, at = track.sentence(offset);
    if (at >= all.length) return;
    _people?.look(href, offset).ignore();
    if (_lines?.now == all[at]) return;
    _lines = (
      book: book,
      edition: edition.id,
      href: href,
      text: track.text,
      now: all[at],
      before: at == 0 ? null : all[at - 1],
      after: at + 1 < all.length ? all[at + 1] : null,
    );
    if (_held == null) notifyListeners();
  }

  void _page(RemoteNow now) {
    final track = _track, edition = _edition, href = _href;
    final from = (now.data['passageStart'] as num?)?.toInt();
    final to = (now.data['passageEnd'] as num?)?.toInt();
    if (track == null || edition == null || href == null) return;
    if (from == null || to == null || to > track.text.length || from >= to) {
      return;
    }
    _people?.look(href, from).ignore();
    if (_lines?.now == (start: from, end: to)) return;
    _lines = (
      book: now.book.id,
      edition: edition.id,
      href: href,
      text: track.text,
      now: (start: from, end: to),
      before: null,
      after: null,
    );
    if (_held == null) notifyListeners();
  }

  Future<void> _ask() async {
    if (_asking) return;
    _asking = true;
    try {
      while (!_closed) {
        final book = _book, href = _now?.href;
        if (book == null || href == null || href == _href) return;
        final edition = _edition ??= await _editions.prepare(
          book,
          opening: false,
        );
        if (_closed || book != _book) continue;
        final text = await _editions.chapter(edition, href);
        if (_closed || book != _book) continue;
        _href = href;
        _track = NarrationTrack(text);
        if (_now?.href == href) _place(_now?.offset ?? 0);
      }
    } on Object catch (_) {
      return;
    } finally {
      _asking = false;
    }
  }

  @override
  void dispose() {
    _closed = true;
    _people?.dispose();
    super.dispose();
  }
}
