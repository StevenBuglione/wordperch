import 'network_native.dart'
    if (dart.library.js_interop) 'network_web.dart'
    as platform;

abstract interface class Network {
  factory Network() => platform.create();
  Future<bool> unmetered();
  void Function() listen(void Function() changed);
}
