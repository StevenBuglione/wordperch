import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/marketplace.dart';

const _release = {
  'source': 'Reading room',
  'signer': 'a3f7',
  'digest': 'sha256:1',
  'channel': 'stable',
  'receipt': 'seen-by-the-owner',
};

Json _item(Json? release) => {
  'id': 'one',
  'name': 'One',
  'icon': 'one',
  'category': 'AI',
  'summary': 'One line',
  'maker': 'WordPerch',
  'version': '1.1.0',
  'size': 61000,
  'gets': <String>[],
  'know': <String>[],
  'sees': <String>[],
  'permissions': <String>[],
  'reviewed': true,
  'state': 'GET',
  'asks': <String>[],
  'release': ?release,
};

Json _update(Json? release) => {
  'kind': 'PLUGIN',
  'id': 'one',
  'name': 'One',
  'icon': 'one',
  'from': '1.0.0',
  'to': '1.1.0',
  'permissions': <String>[],
  'asks': <String>[],
  'automatic': true,
  'rejected': false,
  'later': false,
  'release': ?release,
};

Future<Json> _sent(Future<Object?> Function(PluginShop shop) act) async {
  Json? sent;
  final api = Api(
    Uri.parse('https://example.test/'),
    client: MockClient((request) async {
      if (request.method == 'POST') sent = jsonDecode(request.body) as Json;
      final answer = request.url.path.contains('plugin-updates')
          ? {'automatic': true, 'available': <Json>[], 'recent': <Json>[]}
          : _item(null);
      return http.Response(jsonEncode(answer), 200);
    }),
  );
  addTearDown(api.close);
  await act(PluginShop(api));
  return sent!;
}

Future<List<Json>> _bodies(Json? release) async => [
  await _sent((shop) => shop.get(MarketplaceItem.fromJson(_item(release)))),
  await _sent((shop) => shop.update(PluginUpdate.fromJson(_update(release)))),
];

void main() {
  test('a server that gave no receipt is sent none', () async {
    for (final body in await _bodies(null)) {
      expect(body['version'], '1.1.0');
      expect(body.containsKey('receipt'), isFalse);
    }
  });

  test('a server gets back the receipt it gave', () async {
    for (final body in await _bodies(_release)) {
      expect(body['receipt'], 'seen-by-the-owner');
    }
  });
}
