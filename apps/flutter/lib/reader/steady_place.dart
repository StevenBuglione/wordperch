import 'dart:async';

import 'reading_session.dart';

class SteadyPlace {
  SteadyPlace(this.reader) {
    reader.addListener(_moved);
    reader.speaking.addListener(_moved);
    _often = Timer.periodic(often, (_) => unawaited(keep()));
  }
  static const rest = Duration(milliseconds: 1500);
  static const often = Duration(seconds: 10);
  final ReadingSession reader;
  late final Timer _often;
  Timer? _rest;
  ({String href, int offset, bool moving})? _last;
  bool _busy = false, _again = false, _closed = false;

  void _moved() {
    if (_closed || reader.closed) return;
    final point = (
      href: reader.href,
      offset: reader.offset,
      moving: reader.playing || reader.speaking.value,
    );
    if (point == _last) return;
    _last = point;
    _rest?.cancel();
    if (!point.moving) _rest = Timer(rest, _rested);
  }

  void _rested() {
    if (_busy) {
      _again = true;
    } else {
      unawaited(keep());
    }
  }

  bool get _known {
    final journal = reader.journal;
    final place = journal.saved ?? journal.initial;
    return journal.remote == null &&
        place?.href == reader.href &&
        place?.offset == reader.offset;
  }

  Future<void> keep() async {
    if (_closed || _busy) return;
    if (reader.saving.unsent) {
      reader.changed = true;
    } else if (reader.changed && _known) {
      reader.changed = false;
    }
    if (!reader.changed) return;
    _busy = true;
    try {
      await reader.save();
    } on Object catch (_) {
    } finally {
      _busy = false;
    }
    if (!_again) return;
    _again = false;
    await keep();
  }

  void dispose() {
    _closed = true;
    _rest?.cancel();
    _often.cancel();
    reader.removeListener(_moved);
    reader.speaking.removeListener(_moved);
  }
}
