import "package:uuid/uuid.dart";
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'decode.dart';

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

typedef SaveResult = ({bool moved, Checkpoint? current});

/// Captures one reader, one edition and the last revision actually observed.
/// A 412 is a choice for the reader, never an instruction to overwrite.
class Progress {
  Progress(this.api, this.edition, this.reader);
  final Api api;
  final String edition, reader;
  Map<String, String> get path => {'edition': edition};
  ApiCalls get _calls => ApiCalls(api);

  /// The generated call can't read the 204 the server sends for no place.
  Future<Checkpoint?> current() async {
    final response = await api.call(Operation.getCheckpoint, path: path);
    return response.status == 204
        ? null
        : checkpoint(response.decode(wire.Checkpoint.fromJson));
  }

  Future<SaveResult> save({
    required String href,
    required int offset,
    required int revision,
    String? device,
    String? key,
  }) async {
    if (api.isDisplay) {
      final reply = await _calls.putDisplayEditionsEditionProgress(
        edition: edition,
        body: wire.DisplayProgressSave(
          href: href,
          offset: offset,
          expectedRevision: revision,
        ),
      );
      return (moved: !reply.saved, current: checkpoint(reply.checkpoint));
    }
    final result = await api.call(
      Operation.saveCheckpoint,
      path: path,
      reader: reader,
      idempotencyKey: key ?? operationId(),
      revision: revision,
      allow: {412},
      body: wire.CheckpointRequest(
        href: href,
        offset: offset,
        device: device,
      ).toJson(),
    );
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

  /// Hand-written: a display sends mode `tv`, which the server accepts but
  /// the contract's ChapterCompleteInput.mode enum lacks.
  Future<Set<String>> complete(String href, String mode) async {
    final reply = await api.get(
      Operation.completeChapter,
      path: path,
      body: {'href': href, 'mode': mode},
    );
    return {
      for (final row in (reply['chapters'] as List? ?? []).cast<Json>())
        row['href'] as String,
    };
  }
}

/// A seek requires a fresh writer. Only confirmed reading advances evidence.
/// Retain the same sequence and operation key after an uncertain network result.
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
