import '../domain/server_updates.dart';
import 'api.dart';
import 'workings.dart';

Future<ServerUpdate> readServerUpdate(Api api) async =>
    ServerUpdate.from(await api.get(Operation.serverUpdate));

class ServerUpdateWatch extends Watch<ServerUpdate> {
  ServerUpdateWatch(this.api, {required this.expired});
  final Api api;
  final void Function() expired;
  final _absence = Absence();

  ServerUpdate? get update => facts;
  bool get away => _absence.away;
  bool get late => _absence.tooLong(DateTime.now());
  bool get _changing => update?.changing ?? false;

  @override
  Future<ServerUpdate> ask() => readServerUpdate(api);

  @override
  void arrived() => _absence.ended();

  @override
  void missed(Object error) {
    if (_changing && error is ApiFailure && error.unavailable) {
      _absence.missed(DateTime.now());
    } else {
      failure = error;
    }
    _askAgain(error);
  }

  @override
  Duration? get pause =>
      failure == null && _changing ? const Duration(seconds: 2) : null;

  Future<void> start(String version) =>
      _send(Operation.startServerUpdate, {'version': version});

  Future<void> goBack(String version) =>
      _send(Operation.goBackServer, {'version': version});

  Future<void> automatic({required bool on}) =>
      _send(Operation.chooseAutomaticUpdates, {'on': on});

  Future<void> _send(Operation operation, Json body) async {
    try {
      await send(
        () async => ServerUpdate.from(await api.get(operation, body: body)),
      );
    } on Object catch (error) {
      if (!closed) _askAgain(error);
      rethrow;
    }
  }

  void _askAgain(Object error) {
    if (error is ApiFailure && error.code == 'owner_required') expired();
  }
}
