import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

export 'api/models.g.dart'
    show
        HouseholdDevice,
        SignedInDevice,
        SignedInDeviceKind,
        SignedInDevices,
        TrustedAdminDevice,
        TrustedAdminDevices;

class Devices {
  Devices(Api api) : _calls = ApiCalls(api);
  final ApiCalls _calls;

  Future<SignedInDevices> mine() => _calls.listMyDevices();
  Future<void> rename(String id, String name) => _calls.renameMyDevice(
    id: id,
    body: DeviceName(name_: name),
  );
  Future<void> signOut(String id) => _calls.signOutMyDevice(id: id);
  Future<void> signOutOthers({String? password}) =>
      _calls.signOutMyOtherDevices(body: SignOutOthers(password: password));
  Future<bool> test(String id) async =>
      (await _calls.testMyDevice(id: id)).sent;

  Future<List<HouseholdDevice>> of(String reader) async =>
      (await _calls.adminReaderDevices(id: reader)).devices;
  Future<void> signOutOf(String reader, String device) =>
      _calls.adminSignOutReaderDevice(id: reader, device: device);
}
