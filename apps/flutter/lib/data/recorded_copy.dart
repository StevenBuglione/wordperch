import 'api/models.g.dart' as wire;
import 'plays_here.dart';

class RecordedCopy {
  const RecordedCopy({
    required this.id,
    this.alone = true,
    bool playable = true,
    this.format,
    this.narrator,
    this.length,
    this.left,
    this.percent,
    this.latest = false,
  }) : _readable = playable;

  static RecordedCopy? of(wire.BookRecording? copy) => copy == null
      ? null
      : RecordedCopy(
          id: copy.id,
          alone: copy.alone,
          playable: copy.playable,
          format: copy.format,
          narrator: copy.narrator,
          length: _time(copy.lengthMs),
          left: _time(copy.leftMs),
          percent: copy.percent,
          latest: copy.latest,
        );

  static Duration? _time(int? length) =>
      length == null ? null : Duration(milliseconds: length);

  final String id;
  final bool alone, latest, _readable;
  bool get playable => _readable && playsHere(format);
  String? get unheard => _readable && !playable ? format : null;
  final String? format, narrator;
  final Duration? length, left;
  final int? percent;
}
