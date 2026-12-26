import 'api/models.g.dart' as wire;

class RecordedCopy {
  const RecordedCopy({
    required this.id,
    this.alone = true,
    this.playable = true,
    this.narrator,
    this.length,
    this.left,
    this.percent,
    this.latest = false,
  });

  static RecordedCopy? of(wire.BookRecording? copy) => copy == null
      ? null
      : RecordedCopy(
          id: copy.id,
          alone: copy.alone,
          playable: copy.playable,
          narrator: copy.narrator,
          length: _time(copy.lengthMs),
          left: _time(copy.leftMs),
          percent: copy.percent,
          latest: copy.latest,
        );

  static Duration? _time(int? length) =>
      length == null ? null : Duration(milliseconds: length);

  final String id;
  final bool alone, playable, latest;
  final String? narrator;
  final Duration? length, left;
  final int? percent;
}
