import '../data/api.dart';

class SampleDisplay {
  SampleDisplay(this._paired);
  bool _paired;
  bool _reviewed = false;
  bool _playing = false;
  static const display = {'id': 'sample-tv', 'name': 'Studio TV'};

  Object? reply(String method, String path, Json body) {
    switch ((method, path)) {
      case ('GET', 'devices'):
        return [if (_paired) display];
      case ('DELETE', 'devices/sample-tv') when _paired:
        _paired = false;
        _playing = false;
        return true;
      case ('POST', 'pairings/review'):
        _reviewed = !_paired && body['code'] == 'DEMO0001';
        return _reviewed ? display : null;
      case ('POST', 'pairings/sample-tv/approve')
          when _reviewed && body['code'] == 'DEMO0001':
        _paired = true;
        _reviewed = false;
        return true;
      case ('GET', 'devices/sample-tv/now') when _paired:
        return {
          'deviceId': display['id'],
          'device': display['name'],
          'live': true,
          'mode': 'focus',
          'bookId': 'test',
          'title': 'The River Gate',
          'chapter': 'Chapter 1',
          'playing': _playing,
        };
      case ('POST', 'devices/sample-tv/commands')
          when _paired && const {'play', 'pause'}.contains(body['action']):
        _playing = body['action'] == 'play';
        return true;
    }
    return null;
  }
}
