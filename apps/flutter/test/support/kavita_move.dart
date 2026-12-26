import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;

import 'phone_tour.dart';
import 'server_libraries.dart';

const kavitaReview = {
  'reviewId': '7d0d6fb6-6d3a-4a7e-9d3a-0c7d1f6a2b11',
  'currentGeneration': 3,
  'nextGeneration': 4,
  'origin': 'https://new-kavita.example.test',
  'version': 'v0.8.7',
  'availableLibraries': 3,
  'archived': {'readers': 5, 'titles': 1284, 'checkpoints': 46},
  'expiresAt': 1767216000,
  'matchesCurrentInstallation': false,
};

Future<void> reviewNewKavita(PhoneTour tour, String check) async {
  for (final (key, words) in const [
    ('origin', 'https://new-kavita.example.test'),
    ('authKey', 'synthetic-key'),
  ]) {
    await tour.tester.enterText(find.byKey(ValueKey(key)), words);
  }
  await tour.settle();
  await tour.tap(check);
  await tour.settle(40);
}

final kavitaMoveReplies = <String, Object>{
  ...libraryScenarios.first.replies,
  'POST admin/library/replacement/preview': (http.BaseRequest _) =>
      http.Response(jsonEncode(kavitaReview), 200),
};
