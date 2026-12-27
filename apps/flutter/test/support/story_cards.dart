import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/reader/answers/card.dart';
import 'package:wordperch_playground/reader/television.dart';
import 'package:wordperch_playground/reader/wide/escape.dart';
import 'package:wordperch_playground/ui/a2ui/stage_catalog.dart';
import 'package:wordperch_playground/ui/stage/count.dart';
import 'package:wordperch_playground/ui/stage/edge.dart';
import 'package:wordperch_playground/ui/stage/passage.dart';
import 'package:wordperch_playground/ui/stage/place.dart';
import 'package:wordperch_playground/ui/stage/ties.dart';
import 'package:wordperch_playground/ui/tones.dart';

final samples =
    jsonDecode(File('../../tests/fixtures/cards/stage.json').readAsStringSync())
        as Json;
final cards = (samples['cards'] as List).cast<Json>();

const drawings = <String, Type>{
  'Passage': PassagePicture,
  'Edge': EdgePicture,
  'Ties': TiesPicture,
  'Place': PlacePicture,
  'Count': CountPicture,
};

const screens = <String, Size>{
  'phone': Size(402, 874),
  'tablet': Size(834, 1194),
  'tv': Size(960, 540),
  'web': Size(1440, 900),
};

Json moment(Json card, {Json body = const {}, Json? data}) => {
  'surface': 'one',
  'plain': card['plain'],
  'source': 'quoted',
  'chapter': 2,
  'messages': [
    {
      'version': '1.0',
      'createSurface': {
        'surfaceId': 'one',
        'catalogId': stageCatalogId,
        'components': [stageRoot('${card['card']}')],
        'dataModel': data ?? card['data'],
        ...body,
      },
    },
  ],
};

class Shown {
  Shown(this.tester);
  final WidgetTester tester;
  final asked = <String>[];
  final pages = GlobalKey<NavigatorState>();

  static void screen(WidgetTester tester, Size size) {
    tester.view
      ..physicalSize = size
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
  }

  Future<void> show(
    List<Widget> page, {
    bool tv = false,
    double textScale = 1,
    bool still = false,
  }) async {
    await tester.pumpWidget(
      MaterialApp(
        builder: (context, child) {
          final media = MediaQuery(
            data: MediaQuery.of(context).copyWith(
              textScaler: TextScaler.linear(textScale),
              disableAnimations: still,
            ),
            child: child!,
          );
          return tv
              ? Television(child: media)
              : EscapeCloses(pages: () => pages.currentState, child: media);
        },
        navigatorKey: pages,
        home: Material(
          color: Tones.dark.navigationCanvas,
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: page,
            ),
          ),
        ),
      ),
    );
    await settle();
  }

  Future<void> settle() async {
    for (var i = 0; i < 12; i++) {
      await tester.pump(const Duration(milliseconds: 250));
    }
  }

  PictureCard card(Json moment) => PictureCard(moment, null, ask: asked.add);
}
