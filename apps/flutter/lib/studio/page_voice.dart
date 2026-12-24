import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

import '../data/api.dart';
import 'sample_pages.dart';

typedef _Turn = ({
  String said,
  List<Json> Function() writes,
  bool undoes,
  String answer,
});

class PageVoice {
  PageVoice(this._tell);
  final void Function(Object frame) _tell;
  final _pending = <Timer>[];
  String? _page, _block, _change;
  int _turn = 0, _answer = 0, _wrote = 0;
  Completer<void>? _painted;
  String? _away;
  bool _listens = false, _talking = false;

  static const _script = 3;

  void stop() {
    for (final timer in _pending) {
      timer.cancel();
    }
    _pending.clear();
    _talking = false;
  }

  void _in(int ms, void Function() run) =>
      _pending.add(Timer(Duration(milliseconds: ms), run));

  void _say(Json frame) => _tell(jsonEncode(frame));

  void send(Json sent) {
    switch (sent['type']) {
      case 'open':
        _page = sent['page'] as String?;
        _block = sent['block'] as String?;
        _in(
          260,
          () => _say({
            'type': 'connected',
            'numbered': true,
            'live': true,
            'pages': true,
            'actions': <String>[],
          }),
        );
      case 'page':
        _page = sent['page'] as String?;
        final block = sent['block'] as String?;
        if (block != null && block != _block && !_talking) {
          _block = block;
          _in(1600, _begin);
        }
        _block = block;
      case 'painted':
        _away = sent['outOfSight'] as String?;
        if (!(_painted?.isCompleted ?? true)) _painted!.complete();
      case 'listen':
        _listens = true;
        _in(1500, _begin);
      case 'mute':
        _listens = false;
      case 'cancel':
        stop();
        _say({'type': 'stopped', 'answer': _answer});
      case 'end':
        stop();
    }
  }

  static Json _insert(String id, String kind, String text, String? after) => {
    'type': 'insert',
    'block': {'id': id, 'kind': kind, 'text': text},
    'after': ?after,
  };

  List<Json> get _lines => SamplePages.latest?.lines(_page ?? '') ?? const [];

  _Turn get _next {
    final line = _lines.where((line) => line['id'] == _block).firstOrNull;
    final now = '${line?['text']}'.replaceAll('trusts', 'clings to');
    if (line != null && now != line['text']) {
      return (
        said: 'Say clings to, not trusts.',
        writes: () => [
          {'type': 'change', 'block': _block, 'text': now},
        ],
        undoes: false,
        answer: 'Changed. The rest is as you left it.',
      );
    }
    final last = _lines.lastOrNull?['id'] as String?;
    return switch (_turn) {
      0 => (
        said:
            'Mara trusts the map because it was her mother’s, not because it’s right.',
        writes: () => [
          _insert('talk-why', 'heading', 'Why she trusts it', last),
          _insert(
            'talk-trust',
            'paragraph',
            'Mara trusts the map because it was her mother’s, not because it’s right.',
            'talk-why',
          ),
        ],
        undoes: false,
        answer: 'I put that under its own heading. Does she know it’s wrong?',
      ),
      1 => (
        said: 'I think she does. She’d rather be lost than ask Tomas.',
        writes: () => [
          _insert(
            'talk-lost',
            'callout',
            'She’d rather be lost than ask Tomas.',
            'talk-trust',
          ),
        ],
        undoes: false,
        answer: 'It’s on the page, below why she trusts it.',
      ),
      _ => (
        said: 'Undo that.',
        writes: () => const [],
        undoes: true,
        answer: 'Undone. The first part is still there.',
      ),
    };
  }

  void _begin() {
    if (!_listens || _talking || _page == null || _turn >= _script) return;
    _talking = true;
    final next = _next;
    final turn = ++_turn;
    _say({'type': 'speech', 'turn': turn, 'answer': _answer});
    final words = next.said.split(' ');
    for (final (i, word) in words.indexed) {
      _in(
        180 + i * 170,
        () => _say({'type': 'heard', 'turn': turn, 'text': '$word '}),
      );
    }
    _in(500 + words.length * 170, () {
      _say({'type': 'heard', 'turn': turn, 'text': next.said, 'final': true});
      unawaited(_write(next));
    });
  }

  Future<void> _write(_Turn turn) async {
    final pages = SamplePages.latest;
    await Future<void>.delayed(const Duration(milliseconds: 700));
    final done = turn.undoes
        ? pages?.undo(_change ?? '')
        : pages?.write(_page ?? '', turn.writes());
    if (done != null) {
      _change = done.change;
      final painted = _painted = Completer<void>();
      _say({
        'type': 'wrote',
        'number': ++_wrote,
        'page': done.page,
        'change': done.change,
        'revision': done.revision,
      });
      await painted.future.timeout(
        const Duration(seconds: 4),
        onTimeout: () {},
      );
      await Future<void>.delayed(const Duration(milliseconds: 1500));
    }
    if (!_talking) return;
    final answer = ++_answer;
    final told = switch (_away) {
      'below' => 'I added it further down the page.',
      'above' => 'I added it further up the page.',
      _ => turn.answer,
    };
    _away = null;
    _say({'type': 'speaking', 'answer': answer});
    final long = told.length * 62;
    _tell(_hum(long));
    final words = told.split(' ');
    for (final (i, word) in words.indexed) {
      _in(
        i * 90,
        () => _say({
          'type': 'answer',
          'answer': answer,
          'text': i == 0 ? word : ' $word',
        }),
      );
    }
    _in(
      words.length * 90 + 60,
      () => _say({
        'type': 'answer',
        'answer': answer,
        'text': told,
        'final': true,
      }),
    );
    _in(long + 1200, () {
      _talking = false;
      _begin();
    });
  }

  static Uint8List _hum(int ms) {
    final sound = Int16List(ms * 24);
    for (var i = 0; i < sound.length; i++) {
      final slow = .5 + .5 * math.sin(i / 5200) * math.sin(i / 2100);
      sound[i] = (7000 * slow * math.sin(i / 17)).round();
    }
    return sound.buffer.asUint8List();
  }
}
