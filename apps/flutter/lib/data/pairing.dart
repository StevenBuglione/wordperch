import 'dart:convert';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart'
    show DisplayApproval, DisplayExchange, DisplayRequest;

class Pairing {
  const Pairing(this.api);
  final Api api;
  Future<Json> request(String name) => api.get(
    Operation.requestDisplayPairing,
    body: DisplayRequest(name_: name, apiMajor: 2).toJson(),
  );
  Future<Json?> exchange(Json offer) async {
    final response = await api.call(
      Operation.exchangeDisplayPairing,
      path: {'id': offer['id'] as String},
      body: DisplayExchange(proof: offer['proof'] as String).toJson(),
      allow: {409},
    );
    return response.status == 409 ? null : response.object;
  }

  Future<void> cancel(Json offer) async {
    await ApiCalls(api).cancelDisplayPairing(
      id: offer['id'] as String,
      body: DisplayExchange(proof: offer['proof'] as String),
    );
  }

  String _code(String input) =>
      input.toUpperCase().replaceAll(RegExp('[^A-Z0-9]'), '');
  Future<Json> review(String code) => api.get(
    Operation.reviewDisplayPairing,
    body: DisplayApproval(code: _code(code)).toJson(),
  );
  Future<void> approve(
    String id,
    String code, {
    bool askFirst = false,
    bool? ai,
    bool? aiByUse,
  }) => ApiCalls(api).approveDisplayPairing(
    id: id,
    body: DisplayApproval(
      code: _code(code),
      askFirst: askFirst ? true : null,
      ai: ai,
      aiByUse: aiByUse,
    ),
  );

  Future<List<Json>> devices() async =>
      (jsonDecode(utf8.decode((await api.call(Operation.listDisplays)).bytes))
              as List)
          .cast<Json>();
  Future<void> revoke(String id) => ApiCalls(api).revokeDisplay(id: id);
}
