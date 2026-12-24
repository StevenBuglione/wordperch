import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';

import 'phone_pages.dart';

const _path = 'admin/server-update';
const updateNews = [
  'Your notes from a book now open next to the page they came from.',
  'Listening picks up at the same sentence on every device.',
  'Large libraries open twice as fast.',
];

int _ago(Duration time) =>
    DateTime.now().subtract(time).millisecondsSinceEpoch ~/ 1000;

Json updateState({
  bool newer = false,
  bool updated = false,
  String install = 'managed',
  bool? automatic = true,
  Json more = const {},
}) => {
  'current': updated ? '0.2.0' : '0.1.0',
  'latest': newer || updated ? '0.2.0' : '0.1.0',
  'newer': newer,
  'notes': newer || updated ? 'https://example.test/notes' : null,
  'checks': true,
  'checkedAt': _ago(const Duration(minutes: 5)),
  'install': install,
  'whatsNew': newer || updated ? updateNews : <String>[],
  'automatic': automatic,
  ...more,
};

Json updateChange(
  String state, {
  int percent = 0,
  String kind = 'update',
  bool automatic = false,
  String? code,
}) => {
  'change': {
    'kind': kind,
    'version': kind == 'update' ? '0.2.0' : '0.1.0',
    'state': state,
    'percent': percent,
    'automatic': automatic,
    'at': _ago(const Duration(minutes: 1)),
    if (code != null)
      'problem': {
        'code': code,
        'cause': 'What the server says.',
        'needsPerson': true,
      },
  },
};

Json updateBack({bool keepsWriting = false}) => {
  'back': {
    'version': '0.1.0',
    'since': _ago(const Duration(days: 2)),
    'keepsWriting': keepsWriting,
  },
};

final updateFailed = updateState(
  newer: true,
  more: updateChange(
    'wentBack',
    percent: 100,
    automatic: true,
    code: 'server_not_ready',
  ),
);
final updateRefused = updateState(
  newer: true,
  more: updateChange('refused', percent: 100, code: 'disk_full'),
);

final notConfirmed = http.Response('{"code":"owner_required"}', 403);

class FakeUpdates {
  FakeUpdates(this.state);
  Json state;
  bool silent = false;
  http.Response? refusal;
  final asked = <(String, String, Json)>[];

  http.Response? _answer(http.BaseRequest request) {
    if (silent) {
      return http.Response(jsonEncode({'error': 'unavailable'}), 503);
    }
    if (request is http.Request && request.method != 'GET') {
      asked.add((
        request.method,
        request.url.path.split(_path).last,
        jsonDecode(request.body) as Json,
      ));
      if (refusal case final refusal?) return refusal;
    }
    return http.Response(
      jsonEncode(state),
      200,
      headers: {'content-type': 'application/json'},
    );
  }

  Map<String, Object> get replies => {
    for (final part in ['', '/back', '/automatic']) '$_path$part': _answer,
  };
}

PhonePage _page(
  String name,
  Object reply, {
  List<String> steps = const [],
  Map<String, Object> more = const {},
}) => PhonePage(name, (tour) async {
  await tour.visit(['admin', 'updates']);
  await tour.steps(steps);
}, replies: {_path: reply, ...more});

http.Response? _forbidden() => notConfirmed;

final updatePages = [
  _page('Updates, up to date', updateState()),
  _page('Updates, a new version', updateState(newer: true)),
  _page(
    'Updates, asking first',
    updateState(newer: true),
    steps: ['Update now'],
  ),
  _page(
    'Updates, trying the new version',
    updateState(newer: true, more: updateChange('trying', percent: 38)),
  ),
  _page(
    'Updates, restarting',
    updateState(newer: true, more: updateChange('restarting', percent: 72)),
  ),
  _page(
    'Updates, just updated',
    updateState(
      updated: true,
      more: {...updateChange('done', percent: 100), ...updateBack()},
    ),
  ),
  _page(
    'Updates, going back asks first',
    updateState(updated: true, more: updateBack()),
    steps: ['Go back to 0.1.0'],
  ),
  _page('Updates, went back by itself', updateFailed),
  _page('Updates, nothing changed', updateRefused),
  _page(
    'Updates, on another kind of server',
    updateState(newer: true, install: 'container', automatic: null),
  ),
  _page(
    'Updates, confirm first',
    _forbidden,
    more: {'admin/overview': _forbidden},
  ),
];
