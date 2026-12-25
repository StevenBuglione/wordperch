import '../../domain/catch_up.dart';
import '../../domain/last_lines.dart';
import '../../domain/previously.dart';
import '../../domain/text_anchor.dart';
import '../reading_session.dart';

class RecapLines {
  RecapLines(this.r) : _section = r.section, _place = r.offset, _text = r.text;
  final ReadingSession r;
  final int _section, _place;
  final String _text;
  late final Future<List<RecapLine>> last = _last();

  Future<String?> _chapter(int section) async {
    if (section == _section) return _text;
    try {
      return await r.editions.chapter(r.edition, r.edition.chapters[section]);
    } on Object catch (_) {
      return null;
    }
  }

  RecapLine _line(int section, String text, ReadRange at) => RecapLine(
    words: text.substring(at.start, at.end),
    href: r.edition.chapters[section],
    start: at.start,
    end: at.end,
    last: true,
  );

  Future<List<RecapLine>> _last() async {
    final here = [
      for (final at in lastLines(_text, _place, most: 4, room: 420))
        _line(_section, _text, at),
    ];
    if (here.length > 1 || _section == 0) return here;
    final before = await _chapter(_section - 1);
    if (before == null) return here;
    return [
      for (final at in lastLines(before, before.length, most: 3, room: 420))
        _line(_section - 1, before, at),
      ...here,
    ];
  }

  Future<List<RecapLine>> moments(CatchUp story) async {
    final ending = await last;
    final found = <RecapLine>[];
    for (final item in Previously.key(story)) {
      final line = await _moment(item, [...found, ...ending]);
      if (line != null) found.add(line);
    }
    return found;
  }

  Future<RecapLine?> _moment(CatchUpItem item, List<RecapLine> others) async {
    final from = item.from;
    final section = r.edition.chapters.indexOf(from.href);
    if (section < 0 || section > _section) return null;
    if (section == _section && from.end > _place) return null;
    final text = await _chapter(section);
    var at = text == null ? null : wholeSentence(text, from.start, from.end);
    if (section == _section && at != null && at.end > _place) {
      at = (start: from.start, end: from.end);
    }
    final again =
        at == null ||
        others.any(
          (line) =>
              line.href == from.href &&
              line.end > at!.start &&
              line.start < at.end,
        );
    if (again) {
      return item.words.isEmpty ? null : RecapLine(said: item.words);
    }
    return RecapLine(
      words: text!.substring(at.start, at.end),
      said: item.words,
      href: from.href,
      start: at.start,
      end: at.end,
    );
  }
}
