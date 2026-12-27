import 'dart:async';

import '../chapter_name.dart';
import '../place_store.dart';
import '../reading_session.dart';

typedef ReaderPlace = ({String href, int offset});

abstract interface class ReaderHands {
  ReaderPlace get place;
  int? get chapter;
  int? chapterAt(ReaderPlace place);
  bool get playing;
  Future<bool> go(ReaderPlace to);
  Future<bool> play();
  void pause();
  Future<void> refreshMarks();
}

class SessionHands implements ReaderHands {
  SessionHands(this.reader, this.places, ReaderPlace start)
    : _start = start,
      _begun = (href: reader.href, offset: reader.offset);
  final ReadingSession reader;
  final Places places;
  final ReaderPlace _start, _begun;

  ReaderPlace get _now => (href: reader.href, offset: reader.offset);

  @override
  ReaderPlace get place => _now == _begun ? _start : _now;

  @override
  int? get chapter => chapterHeard(reader, (reader.section, reader.offset));

  @override
  int? chapterAt(ReaderPlace place) {
    final section = reader.edition.chapters.indexOf(place.href);
    return section < 0 ? null : chapterHeard(reader, (section, place.offset));
  }

  @override
  bool get playing =>
      reader.focus ? reader.playing : reader.narrating?.call() ?? false;

  @override
  Future<bool> go(ReaderPlace to) async {
    final section = reader.edition.chapters.indexOf(to.href);
    if (section < 0) return false;
    pause();
    if (section == reader.section) {
      reader.seek(to.offset);
    } else {
      await reader.load(section, to.offset);
    }
    return _now == to;
  }

  @override
  Future<bool> play() async {
    if (playing) return true;
    if (reader.focus) {
      reader.toggle();
      return reader.playing;
    }
    if (!reader.listening) reader.listen();
    for (var tries = 0; tries < 40 && reader.setNarration == null; tries++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
    }
    reader.setNarration?.call(true);
    for (var tries = 0; tries < 20 && !playing; tries++) {
      await Future<void>.delayed(const Duration(milliseconds: 50));
    }
    return playing;
  }

  Future<void> readOn(ReaderPlace from) async {
    if (await go(from)) await play();
  }

  @override
  void pause() {
    reader.stopVoice?.call();
    reader.pause();
  }

  @override
  Future<void> refreshMarks() async {
    await Future.wait([places.refresh(), reader.refreshMarks()]);
  }
}

class CallHands implements ReaderHands {
  CallHands(this._opened, this._page);
  final ReaderPlace _opened;
  final ReaderPlace? Function() _page;

  @override
  ReaderPlace get place => _page() ?? _opened;

  @override
  int? get chapter => null;

  @override
  int? chapterAt(ReaderPlace place) => null;

  @override
  bool get playing => false;

  @override
  Future<bool> go(ReaderPlace to) async => false;

  @override
  Future<bool> play() async => false;

  @override
  void pause() {}

  @override
  Future<void> refreshMarks() async {}
}
