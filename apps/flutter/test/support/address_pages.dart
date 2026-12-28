import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';

import 'phone_pages.dart';

const samplePlace = 'shelf-4k2m9x.sample.example.test';
const sampleOrigin = 'https://$samplePlace';
const _path = 'admin/server-address';

Json addressState(
  String phase, {
  String? reach = 'private',
  int percent = 0,
  Json more = const {},
}) => {
  'available': true,
  'reach': reach,
  'phase': phase,
  'percent': percent,
  'endsSoon': false,
  ...more,
};

final addressOff = addressState('off', reach: null);

Json addressReady({
  String reach = 'private',
  bool endsSoon = false,
  int days = 90,
}) => addressState(
  'ready',
  reach: reach,
  percent: 100,
  more: {
    'origin': sampleOrigin,
    'signedInUntil':
        DateTime.now().add(Duration(days: days)).millisecondsSinceEpoch ~/ 1000,
    'endsSoon': endsSoon,
  },
);

Json addressTrouble(String code) => addressState(
  'trouble',
  percent: 100,
  more: {
    'origin': sampleOrigin,
    'problem': {
      'code': code,
      'cause': 'What the server says.',
      'needsPerson': true,
    },
  },
);

final addressSignIn = addressState(
  'signIn',
  percent: 15,
  more: {'link': 'https://example.test/sign-in'},
);

class FakeAddress {
  FakeAddress(this.state);
  Json state;
  bool silent = false;
  int looks = 0;
  final chosen = <Json>[];

  http.Response? _answer(http.BaseRequest request) {
    if (silent) {
      return http.Response(jsonEncode({'error': 'unavailable'}), 503);
    }
    if (request is http.Request && request.method == 'PUT') {
      chosen.add(jsonDecode(request.body) as Json);
    } else {
      looks++;
    }
    return http.Response(
      jsonEncode(state),
      200,
      headers: {'content-type': 'application/json'},
    );
  }

  Map<String, Object> get replies => {_path: _answer};
}

PhonePage _page(String name, Json state, [List<String> steps = const []]) =>
    PhonePage(
      name,
      (tour) async {
        await tour.visit(['admin', 'address']);
        await tour.steps(steps);
      },
      replies: {_path: state},
      admin: true,
    );

final addressPages = [
  _page('Secure address', addressOff),
  _page('Open the sign-in page to the internet', addressOff, [
    'Family too',
    'Make a secure address',
  ]),
  _page('Sign in to Tailscale', addressSignIn),
  _page(
    'A secure address being checked',
    addressState('checking', percent: 85),
  ),
  _page('A secure address that works', addressReady()),
  _page('A Tailscale sign-in that ends', addressReady(endsSoon: true, days: 9)),
  _page(
    'A secure address with a problem',
    addressTrouble('tailscale_sign_in_ended'),
  ),
  _page('Your own address', {
    ...addressOff,
    'available': false,
    'ownAddress': 'https://books.example.com',
  }),
];
