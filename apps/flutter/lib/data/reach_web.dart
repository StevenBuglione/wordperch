import '../domain/barrier.dart';
import 'reach.dart';

Reach create() => const _NoReach();

class _NoReach implements Reach {
  const _NoReach();
  @override
  Future<Barrier?> barrier(Uri server) async => null;
  @override
  Future<void> openTailscale() async {}
  @override
  Future<void> openStore() async {}
  @override
  Future<void> openNetwork() async {}
  @override
  void Function() listen(void Function() changed) => () {};
}
