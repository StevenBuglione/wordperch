import '../domain/barrier.dart';
import 'reach_native.dart'
    if (dart.library.js_interop) 'reach_web.dart'
    as platform;

abstract interface class Reach {
  factory Reach() => platform.create();
  Future<Barrier?> barrier(Uri server);
  Future<void> openTailscale();
  Future<void> openStore();
  Future<void> openNetwork();
  void Function() listen(void Function() changed);
}
