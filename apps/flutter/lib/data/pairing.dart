import 'dart:convert';
import 'api.dart';

class Pairing {
  const Pairing(this.api);
  final Api api;
  Future<Json> request(String name) => api.get(
    Operation.requestDisplayPairing,
    body: {'name': name, 'apiMajor': 2},
  );
  Future<Json?> exchange(Json offer) async {
    final response = await api.call(
      Operation.exchangeDisplayPairing,
      path: {'id': offer['id'] as String},
      body: {'proof': offer['proof']},
      allow: {409},
    );
    return response.status == 409 ? null : response.object;
  }

  Future<void> cancel(Json offer) async {
    await api.call(
      Operation.cancelDisplayPairing,
      path: {'id': offer['id'] as String},
      body: {'proof': offer['proof']},
    );
  }

  String _code(String input) =>
      input.toUpperCase().replaceAll(RegExp('[^A-Z0-9]'), '');
  Future<Json> review(String code) =>
      api.get(Operation.reviewDisplayPairing, body: {'code': _code(code)});
  Future<void> approve(String id, String code) async {
    await api.call(
      Operation.approveDisplayPairing,
      path: {'id': id},
      body: {'code': _code(code)},
    );
  }

  Future<List<Json>> devices() async =>
      (jsonDecode(utf8.decode((await api.call(Operation.listDisplays)).bytes))
              as List)
          .cast<Json>();
  Future<void> revoke(String id) async {
    await api.call(Operation.revokeDisplay, path: {'id': id});
  }
}
