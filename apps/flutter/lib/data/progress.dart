import 'package:uuid/uuid.dart';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'decode.dart';
import 'which_reading.dart';

typedef Checkpoint = ({
  String href,
  int offset,
  int revision,
  String? device,
  int? at,
});
Checkpoint checkpoint(wire.Checkpoint d) => (
  href: d.href,
  offset: d.offset,
  revision: d.revision,
  device: d.savedBy,
  at: d.savedAt,
);

Json encodePlace(Checkpoint value) => {
  'href': value.href,
  'offset': value.offset,
  'revision': value.revision,
  'savedBy': ?value.device,
  'savedAt': ?value.at,
};

typedef LibraryOffer = ({
  String library,
  String href,
  int offset,
  int percent,
  String? chapter,
  int readAt,
});

LibraryOffer? _offer(wire.LibraryPlace? place) => place == null
    ? null
    : (
        library: place.name_,
        href: place.href,
        offset: place.offset,
        percent: place.progressPercent,
        chapter: place.chapterTitle,
        readAt: place.readAt,
      );

typedef SaveResult = ({bool moved, Checkpoint? current});

class Progress {
  Progress(this.api, this.edition, this.reader);
  final Api api;
  final String edition, reader;
  LibraryOffer? offer;
  bool estimate = false;
  int? began;
  Map<String, String> get path => {'edition': edition};
  ApiCalls get _calls => ApiCalls(api);

  Future<Checkpoint?> current() async {
    final response = await api.call(Operation.getCheckpoint, path: path);
    began = response.began;
    final place = response.status == 204
        ? null
        : response.decode(wire.Checkpoint.fromJson);
    offer = _offer(place?.library);
    estimate = place?.estimate ?? false;
    return place == null ? null : checkpoint(place);
  }

  Future<SaveResult> save({
    required String href,
    required int offset,
    required int revision,
    String? device,
    String? key,
    WhichReading reading = anyReading,
  }) async {
    if (api.isDisplay) {
      final answer = await api.call(
        Operation.putDisplayEditionsEditionProgress,
        path: path,
        reading: reading,
        body: wire.DisplayProgressSave(
          href: href,
          offset: offset,
          expectedRevision: revision,
        ).toJson(),
      );
      began = answer.began;
      final reply = answer.decode(wire.DisplaySaveReply.fromJson);
      return (moved: !reply.saved, current: checkpoint(reply.checkpoint));
    }
    final result = await api.call(
      Operation.saveCheckpoint,
      path: path,
      reader: reader,
      idempotencyKey: key ?? operationId(),
      revision: revision,
      reading: reading,
      allow: {412},
      body: wire.CheckpointRequest(
        href: href,
        offset: offset,
        device: device,
      ).toJson(),
    );
    began = result.began;
    if (result.status == 412) {
      final current = result.decode(wire.StaleCheckpoint.fromJson).current;
      return (
        moved: true,
        current: current == null ? null : checkpoint(current),
      );
    }
    return (
      moved: false,
      current: checkpoint(result.decode(wire.Checkpoint.fromJson)),
    );
  }

  Future<Writer> start(String href, int offset, int baseRevision) async {
    final data = await _calls.startReadingWriter(
      edition: edition,
      body: wire.ReadingWriterInput(
        href: href,
        offset: offset,
        baseRevision: baseRevision,
      ),
    );
    return Writer._(api, edition, data.epoch, data.offset);
  }

  Future<wire.ReadingReach> reach() =>
      _calls.getEditionsEditionReadRangesReach(edition: edition);

  Future<Set<String>> complete(String href, String mode) async {
    final reply = await _calls.completeChapter(
      edition: edition,
      body: wire.ChapterCompleteInput(
        href: href,
        mode: wire.ChapterCompleteInputMode.fromJson(mode),
      ),
    );
    return {for (final row in reply.chapters) row.href};
  }
}

class Writer {
  Writer._(this.api, this.edition, this.epoch, this.end);
  final Api api;
  final String edition, epoch;
  int end, _sequence = 0;
  bool _busy = false, _stopped = false;
  ({String id, int offset})? _pending;
  Future<void> confirm(int offset) async {
    if (_stopped || _busy || offset <= end) {
      throw StateError('Expected a forward reading range');
    }
    final pending = _pending ??= (id: const Uuid().v4(), offset: offset);
    if (pending.offset != offset) {
      throw StateError('A previous range needs confirmation');
    }
    _busy = true;
    try {
      final next = _sequence + 1;
      final response = await ApiCalls(api).acknowledgeReading(
        edition: edition,
        body: wire.ReadingBatch(
          epoch: epoch,
          sequence: next,
          end: offset,
          operationId: pending.id,
        ),
      );
      if (response.sequence != next || response.end != offset) {
        throw const ApiFailure(409, 'range_conflict');
      }
      _sequence = next;
      end = offset;
      _pending = null;
    } finally {
      _busy = false;
    }
  }

  Future<void> stop() async {
    if (_stopped) return;
    _stopped = true;
    await ApiCalls(api).releaseReadingWriter(edition: edition, epoch: epoch);
  }
}
