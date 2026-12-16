import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/voice_lab/turn.dart';
import 'package:wordperch_playground/voice_lab/vocabulary.dart';

const _token = '12345678-abcd-4567-abcd-012345678900';
const _request = 'Please add a bookmark here.';
const _answer = 'Your bookmark is saved.';
const _saved = {
  'id': _token,
  'bookId': 'sample',
  'href': 'a.xhtml',
  'offset': 0,
  'excerpt': BookmarkTurn.excerpt,
  'createdAt': 123,
};
const _grant = {'operationId': _token};

void main() {
  test(
    'only the complete save request or a distinct withdrawal is recognized',
    () {
      for (final s in [
        _request,
        'Please, add a book mark here!',
        'please add a bookmark here',
      ]) {
        expect(saveRequest(s), isTrue);
        expect(withdrawal(s), isFalse);
      }
      for (final s in [
        'Cancel',
        'Stop!',
        'Please cancel that.',
        'Never mind.',
        'Don’t add a bookmark here.',
      ]) {
        expect(withdrawal(s), isTrue);
        expect(saveRequest(s), isFalse);
      }
      for (final s in [
        'Undo',
        'Cancel and $_request',
        'Stop reading',
        'Do not stop',
        'Please add',
        'Do not $_request',
        '$_request and delete it.',
      ]) {
        expect(saveRequest(s) || withdrawal(s), isFalse);
      }
    },
  );

  test('only explicit acknowledgments may play, with bounded punctuation', () {
    for (final s in [
      _answer,
      'Done, your bookmark saved.',
      'Done, I’ve saved the bookmark.',
      'Sure, adding it now.Done, your bookmark saved.',
      'Bookmark added.',
      'Done, saved right here.',
      "I've bookmarked your place.",
      "Your bookmark's saved.",
      'I’ve saved your place.',
      'Your spot is saved.',
      'Saved your reading position.',
      'Done, I saved this spot for you.',
    ]) {
      expect(confirmation(s), isTrue, reason: s);
    }
    for (final pause in [' — ', '—', ' – ', '\u00a0', '\u202f']) {
      expect(confirmation('Done${pause}I’ve saved a bookmark.'), isTrue);
      expect(confirmation('Done${pause}I’ve not added a bookmark.'), isFalse);
    }
    for (final s in [
      '',
      'Your bookmark is not saved.',
      "I can't add your bookmark.",
      'Bookmark saved?',
      'Bookmark saved. Bookmark saved.',
      'Sure, adding it now.',
      'I saved the bookmark and deleted it.',
      'Saved 2 bookmarks',
      'Saved it.',
      'Done.',
      'Saved your place?',
      'Saved your spot in the next book.',
      for (final u in [
        '\u202e',
        '\u200b',
        '\u2068',
        '\u0000',
        '\u2026',
        '\u061f',
      ])
        'Done${u}I’ve saved a bookmark.',
    ]) {
      expect(confirmation(s), isFalse, reason: s);
    }
  });

  test('credit estimates preserve signed 64-bit precision in millionths', () {
    for (final bad in [
      '',
      '001',
      '0',
      '-1',
      '9223372036854775808',
      'unknown',
      '1.2',
    ]) {
      expect(creditEstimate(bad), isNull);
    }
    expect(creditEstimate('1'), '0.000001');
    expect(creditEstimate('1000000'), '1');
    expect(creditEstimate('1001000'), '1.001');
    expect(creditEstimate('9223372036854775807'), '9223372036854.775807');
  });

  for (final scenario in [
    'ok',
    'lost commit',
    'lost receipt',
    'lost undo',
    'wrong position',
    'changed row',
    'expired',
    'forbidden',
    'stopped',
    'withdrawal',
    'late grant',
    'negation',
    'unexpected undo',
  ]) {
    test('one voice grant / $scenario', () async {
      final calls = <String>[];
      late BookmarkTurn turn;
      final api = Api(
        Uri.parse('http://127.0.0.1'),
        client: MockClient((r) async {
          final step = r.url.pathSegments.last;
          calls.add(step);
          expect(r.method, 'POST');
          expect(
            r.url.path,
            '/api/v2/books/sample/intelligence/bookmark/$step',
          );
          expect(
            jsonDecode(r.body),
            step == 'prepare' ? {'readerId': 'r'} : _grant,
          );
          switch (step) {
            case 'prepare':
              if (scenario == 'late grant') turn.stop();
              return http.Response(jsonEncode(_grant), 200);
            case 'cancel':
              return http.Response('', 204);
            case 'commit':
              if (scenario == 'stopped') turn.stop();
              if (scenario == 'lost commit') {
                throw http.ClientException('offline');
              }
              if (scenario == 'forbidden') return http.Response('{}', 403);
              return http.Response(jsonEncode(_saved), 200);
            case 'receipt':
              if (scenario == 'expired') return http.Response('{}', 404);
              if (scenario == 'lost receipt' && calls.length == 3) {
                throw http.ClientException('offline');
              }
              return http.Response(
                jsonEncode({
                  ..._saved,
                  if (scenario == 'wrong position') 'offset': 1,
                  if (scenario == 'changed row') 'createdAt': 124,
                }),
                200,
              );
            case 'undo':
              if (scenario == 'lost undo') {
                throw http.ClientException('offline');
              }
              return http.Response(
                '',
                scenario == 'unexpected undo' ? 200 : 204,
              );
            default:
              fail('Unexpected operation');
          }
        }),
      );
      addTearDown(api.close);
      turn = BookmarkTurn(api, 'r', 'sample');
      if (scenario == 'late grant') {
        expect(await turn.prepare(), isFalse);
        expect(calls, ['prepare', 'cancel']);
        return;
      }
      expect(await turn.prepare(), isTrue);
      expect(await turn.prepare(), isFalse);
      expect(turn.acceptsReply(_answer), isFalse);
      if (scenario == 'withdrawal') expect(turn.withdraw('Cancel'), isTrue);
      final saving = turn.save(
        scenario == 'negation' ? 'Do not $_request' : _request,
      );
      expect(await turn.save(_request), isFalse);
      if (['forbidden', 'expired', 'lost receipt'].contains(scenario)) {
        await expectLater(saving, throwsA(isA<ApiFailure>()));
      } else {
        expect(
          await saving,
          [
            'ok',
            'lost commit',
            'lost undo',
            'unexpected undo',
          ].contains(scenario),
        );
      }
      final verified = turn.receipt == Receipt.verified;
      expect(turn.acceptsReply(_answer), verified);
      expect(turn.withdraw('Cancel'), isFalse);
      expect(await turn.undo(), isFalse);
      turn.stop();
      await turn.cancelPending();
      expect(turn.acceptsReply(_answer), isFalse);
      if (scenario == 'stopped') {
        expect(turn.receipt, Receipt.unconfirmed);
        expect(await turn.checkSaved(), isTrue);
        expect(turn.acceptsReply(_answer), isFalse);
        expect(calls, ['prepare', 'commit', 'cancel', 'receipt']);
      }
      if (scenario == 'lost receipt') {
        expect(turn.receipt, Receipt.unconfirmed);
        expect(await turn.checkSaved(), isTrue);
        expect(turn.acceptsReply(_answer), isFalse);
        expect(calls, ['prepare', 'commit', 'receipt', 'cancel', 'receipt']);
      }
      expect(await turn.checkSaved(), isFalse);
      if (verified || scenario == 'lost receipt' || scenario == 'stopped') {
        if (scenario == 'lost undo' || scenario == 'unexpected undo') {
          await expectLater(turn.undo(), throwsA(isA<ApiFailure>()));
          expect(turn.receipt, Receipt.removalUnknown);
        } else {
          expect(await turn.undo(), isTrue);
          expect(turn.receipt, Receipt.removed);
        }
        expect(calls.where((v) => v == 'undo'), hasLength(1));
      } else {
        expect(calls.last, 'cancel');
        expect(calls, isNot(contains('undo')));
      }
      expect(await turn.undo(), isFalse);
      expect(
        calls.where((v) => v == 'commit'),
        hasLength(['withdrawal', 'negation'].contains(scenario) ? 0 : 1),
      );
    });
  }
}
