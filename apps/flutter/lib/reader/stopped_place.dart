import '../data/api.dart' show ApiFailure;
import '../data/catalog.dart';
import '../data/progress.dart';
import '../domain/catch_up.dart';
import '../domain/text_anchor.dart';
import 'again.dart';
import 'reading_session.dart';

class StoppedPlace {
  StoppedPlace(this.r);
  final ReadingSession r;

  KeptSpot? _kept;
  Checkpoint? _further;
  bool _unmarked = false;

  static const apart = 400;
  static const _lettersAMinute = 1000;

  bool get lookingBack => _kept?.held ?? false;
  Checkpoint? get further => _further;
  BookSpot get _shown => (chapter: r.section, offset: r.offset);
  BookSpot get place => switch (_kept) {
    final spot? when spot.held => spot.kept,
    _ => _shown,
  };
  int? within(String href) => switch (_kept) {
    final spot?
        when spot.held &&
            !_unmarked &&
            r.edition.chapters[spot.kept.chapter] == href =>
      spot.kept.offset,
    _ => null,
  };
  double? get fraction {
    final at = place;
    return r.fractionAt(r.edition.chapters[at.chapter], at.offset);
  }

  void unmark() {
    if (_unmarked) return;
    _unmarked = true;
    r.refresh();
  }

  void follow() {
    if (r.closed) return;
    if (_further case final there?
        when !_beyond(there) && !startedAgain && !r.journal.begun) {
      _further = null;
    }
    final now = _kept?.turnedTo(_shown);
    _kept = now != null && now.held ? now : null;
  }

  void lookBack(CatalogBook book, Checkpoint? place) {
    if (r.original || !_returns(book, place)) return;
    final stopped = r.offset, first = r.text.indexOf('\n\n');
    final start = breakBefore(
      r.text,
      stopped,
      heading: first > 0 && first < 120 ? first + 2 : 0,
    );
    if (start >= stopped || !validOffsets(r.text, start, start)) return;
    _kept = KeptSpot.lookingBack(
      kept: _shown,
      from: (chapter: r.section, offset: start),
    );
    r.seek(start);
  }

  bool _returns(CatalogBook book, Checkpoint? place) {
    final at = place?.at;
    if (at == null || book.loan != null) return false;
    final saved = DateTime.fromMillisecondsSinceEpoch(at * 1000);
    return ReturnToBook(
          away: DateTime.now().difference(saved),
          read: Duration(minutes: _before ~/ _lettersAMinute),
          opening:
              book.percent >= 100 ||
                  book.status == 'finished' ||
                  book.finishedAt != null
              ? BookOpening.finished
              : BookOpening.resumed,
        ).size !=
        CatchUpSize.nothing;
  }

  int get _before {
    var before = r.offset;
    for (final chapter in r.edition.chapters.take(r.section)) {
      before += r.edition.lengthOf(chapter) ?? 0;
    }
    return before;
  }

  bool _beyond(Checkpoint checkpoint) {
    final at = place, there = r.edition.chapters.indexOf(checkpoint.href);
    return there > at.chapter ||
        there == at.chapter && checkpoint.offset > at.offset + apart;
  }

  bool get startedAgain {
    final last = r.journal.saved ?? r.journal.initial;
    if (last == null) return false;
    return (r.fractionAt(last.href, last.offset) ?? 0) * 100 >= finishedPercent;
  }

  Future<void> lookElsewhere() async {
    if (r.editions.saved != null || r.editions.api.isDisplay) return;
    try {
      final found = await r.journal.elsewhere();
      if (r.closed) return;
      _further =
          found != null && (_beyond(found) || startedAgain || r.journal.begun)
          ? found
          : null;
      r.refresh();
    } on ApiFailure catch (_) {}
  }

  Future<void> goFurther() async {
    final there = _further;
    if (there == null) return;
    _further = null;
    _kept = null;
    r.journal.take(there);
    await r.useRemote();
  }
}
