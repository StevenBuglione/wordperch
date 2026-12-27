import '../../domain/recording.dart';
import '../api.dart';
import '../api/models.g.dart';
import '../which_reading.dart';
import 'storage.dart';

bool _validHearing(Json left) =>
    left['recording'] is String &&
    left['version'] is String &&
    left['part'] is int &&
    left['at'] is int &&
    left['revision'] is int &&
    left['parts'] is List;

class LeftHearing {
  LeftHearing(this.data);
  final Json data;

  static LeftHearing of(
    String recording, {
    required String version,
    required RecordedPlace place,
    required int revision,
    required List<AudiobookPart> parts,
    WhichReading reading = anyReading,
  }) => LeftHearing({
    'recording': recording,
    'version': version,
    'part': place.part,
    'at': place.at,
    'revision': revision,
    ...reading.kept,
    'parts': [for (final part in parts) part.toJson()],
  });

  String get recording => data['recording'] as String;
  String get version => data['version'] as String;
  int get revision => data['revision'] as int;
  WhichReading get reading => readingIn(data);
  RecordedPlace get place => (part: data['part'] as int, at: data['at'] as int);
  List<AudiobookPart> get parts => [
    for (final part in (data['parts'] as List).cast<Json>())
      AudiobookPart.fromJson(part),
  ];
}

class LeftHearings {
  LeftHearings(QueueStore store, String owner)
    : _queue = StoredQueue(store, 'places.left.heard.$owner', _validHearing);
  final StoredQueue _queue;

  Future<List<LeftHearing>> all() async {
    await _queue.refresh();
    return [for (final left in _queue.items) LeftHearing(left)];
  }

  Future<void> keep(LeftHearing left) => _queue.update(
    (all) => all
      ..removeWhere((other) => other['recording'] == left.recording)
      ..add(left.data),
  );

  Future<LeftHearing?> of(String recording) async =>
      (await all()).where((left) => left.recording == recording).firstOrNull;

  Future<void> remove(LeftHearing left) => _queue.update(
    (all) => all.removeWhere((other) => same.equals(other, left.data)),
  );
}
