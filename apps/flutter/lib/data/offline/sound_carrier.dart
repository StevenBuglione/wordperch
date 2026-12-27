import '../device_storage.dart';
import 'sound_carrier_host.dart'
    if (dart.library.js_interop) 'sound_carrier_web.dart'
    as host;

typedef SoundOrder = ({
  String recording,
  int part,
  Uri address,
  int bytes,
  String? tag,
  bool metered,
});

typedef SoundAnswer = ({
  String recording,
  int part,
  int status,
  String? code,
  String? tag,
  bool stored,
});

typedef SoundsSeen = ({
  List<SoundAnswer> answers,
  Map<String, int> have,
  Set<String> waits,
});

abstract interface class SoundCarrier {
  Future<void> order(String owner, String? cookie, List<SoundOrder> files);
  Future<SoundsSeen> look(String owner);
  Future<void> stop([String? recording]);
  void Function() listen(void Function() changed);
}

SoundCarrier? deviceCarrier() =>
    DeviceStorage.ephemeral == null ? host.deviceCarrier() : null;
