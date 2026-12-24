import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show AddressChoiceReach;
import 'package:wordperch_playground/data/server_address.dart';
import 'package:wordperch_playground/data/server_updates.dart';

import 'support/address_pages.dart';
import 'support/update_pages.dart';

class _Server {
  _Server(this.state);
  Json state;
  int status = 200, asked = 0;
  Completer<void>? held;

  late final api = Api(
    Uri.parse('https://books.example.test'),
    client: MockClient((request) async {
      asked++;
      final answer = jsonEncode(status == 200 ? state : {'code': code});
      final given = status;
      await held?.future;
      return http.Response(
        answer,
        given,
        headers: {'content-type': 'application/json'},
      );
    }),
  );
  String code = 'unavailable';
}

void main() {
  testWidgets('an update is followed until it ends', (tester) async {
    final server = _Server(
      updateState(newer: true, more: updateChange('trying', percent: 38)),
    );
    final watch = ServerUpdateWatch(server.api, expired: () {});
    await watch.look();
    expect(watch.update!.changing, isTrue);

    server.status = 503;
    await tester.pump(const Duration(seconds: 2));
    await tester.pump();
    expect(watch.away, isTrue);
    expect(watch.failure, isNull);

    server
      ..status = 200
      ..state = updateState(updated: true);
    await tester.pump(const Duration(seconds: 2));
    await tester.pump();
    expect(watch.away, isFalse);
    expect(watch.update!.current, '0.2.0');

    final asked = server.asked;
    await tester.pump(const Duration(minutes: 1));
    expect(server.asked, asked);
    watch.dispose();
  });

  testWidgets('a refusal reaches the page and keeps the facts', (tester) async {
    final server = _Server(updateState(newer: true));
    var expired = 0;
    final watch = ServerUpdateWatch(server.api, expired: () => expired++);
    await watch.look();
    server
      ..status = 403
      ..code = 'owner_required';
    await expectLater(watch.start('0.2.0'), throwsA(isA<ApiFailure>()));
    expect(expired, 1);
    expect(watch.busy, isFalse);
    expect(watch.failure, isNull);
    expect(watch.update!.latest, '0.2.0');
    watch.dispose();
  });

  testWidgets('an answer that comes after the page is gone is dropped', (
    tester,
  ) async {
    final server = _Server(updateState())..held = Completer();
    final watch = ServerUpdateWatch(server.api, expired: () {});
    final looking = watch.look();
    watch.dispose();
    server.held!.complete();
    await looking;
    expect(watch.update, isNull);
  });

  testWidgets('a secure address is followed while it is made', (tester) async {
    final server = _Server(addressState('starting', percent: 5));
    final watch = ServerAddressWatch(server.api);
    await watch.turnTo(AddressChoiceReach.private);
    expect(watch.reach, AddressChoiceReach.private);

    server.state = addressReady();
    await tester.pump(const Duration(seconds: 2));
    await tester.pump();
    final asked = server.asked;
    await tester.pump(const Duration(minutes: 1));
    expect(server.asked, asked);
    watch.dispose();
  });
}
