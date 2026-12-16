import "package:uuid/uuid.dart";
import 'api.dart';

typedef Checkpoint = ({
  String href,
  int offset,
  int revision,
  String? device,
  int? at,
});
Checkpoint checkpoint(Json d) => (
  href: d['href'] as String,
  offset: d['offset'] as int,
  revision: d['revision'] as int,
  device: d['savedBy'] as String?,
  at: d['savedAt'] as int?,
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
  Future<Checkpoint?> current() async {
    final response = await api.call(Operation.getCheckpoint, path: path);
    return response.status == 204 ? null : checkpoint(response.object);
  }

  Future<SaveResult> save({
    required String href,
    required int offset,
    required int revision,
    String? device,
    String? key,
  }) async {
    if (api.isDisplay) {
      final reply = await api.get(
        Operation.putDisplayEditionsEditionProgress,
        path: path,
        body: {'href': href, 'offset': offset, 'expectedRevision': revision},
      );
      return (
        moved: reply['saved'] != true,
        current: checkpoint(reply['checkpoint'] as Json),
      );
    }
    final result = await api.call(
      Operation.saveCheckpoint,
      path: path,
      reader: reader,
      idempotencyKey: key ?? operationId(),
      revision: revision,
      allow: {412},
      body: {'href': href, 'offset': offset, 'device': ?device},
    );
    if (result.status == 412) {
      final current = result.object['current'] as Json?;
      return (
        moved: true,
        current: current == null ? null : checkpoint(current),
      );
    }
    return (moved: false, current: checkpoint(result.object));
  }

  Future<Writer> start(String href, int offset, int baseRevision) async {
    final data = await api.get(
      Operation.startReadingWriter,
      path: path,
      body: {'href': href, 'offset': offset, 'baseRevision': baseRevision},
    );
    return Writer._(
      api,
      edition,
      data['epoch'] as String,
      data['offset'] as int,
    );
  }

  Future<Json> reach() =>
      api.get(Operation.getEditionsEditionReadRangesReach, path: path);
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
      final response = await api.get(
        Operation.acknowledgeReading,
        path: {'edition': edition},
        body: {
          'epoch': epoch,
          'sequence': next,
          'end': offset,
          'operationId': pending.id,
        },
      );
      if (response['sequence'] != next || response['end'] != offset) {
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
    await api.call(
      Operation.releaseReadingWriter,
      path: {'edition': edition, 'epoch': epoch},
    );
  }
}
