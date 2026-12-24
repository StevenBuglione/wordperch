import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'workings.dart';

class ServerAddressWatch extends Watch<ServerAddress> {
  ServerAddressWatch(Api api) : _calls = ApiCalls(api);
  final ApiCalls _calls;
  bool away = false;

  static final _offers = Expando<bool>();
  static bool? known(Api api) => _offers[api];
  static Future<bool> offered(Api api) async {
    try {
      final found = await ApiCalls(api).serverAddress();
      return _offers[api] = found.available || found.ownAddress != null;
    } on ApiFailure catch (failure) {
      return failure.status == 404 ? _offers[api] = false : known(api) ?? false;
    } on Object {
      return known(api) ?? false;
    }
  }

  ServerAddress? get address => facts;

  bool get _making => switch (address) {
    final found? =>
      found.reach != null &&
          found.problem == null &&
          found.phase != ServerAddressPhase.ready,
    null => false,
  };

  AddressChoiceReach? get reach => switch (address?.reach) {
    ServerAddressReach.private => AddressChoiceReach.private,
    ServerAddressReach.public => AddressChoiceReach.public,
    null => null,
  };

  @override
  Future<ServerAddress> ask() => _calls.serverAddress();

  @override
  void arrived() => away = false;

  @override
  void missed(Object error) {
    away = _making && error is ApiFailure && error.unavailable;
    failure = away ? null : error;
  }

  @override
  Duration? get pause => switch (address) {
    _ when failure != null => null,
    _ when _making => const Duration(seconds: 2),
    ServerAddress(reach: != null, problem: != null) => const Duration(
      seconds: 15,
    ),
    _ => null,
  };

  Future<void> turnTo(AddressChoiceReach? reach) =>
      send(() => _calls.chooseServerAddress(body: AddressChoice(reach: reach)));

  Future<void> tryAgain() => turnTo(reach);
}
