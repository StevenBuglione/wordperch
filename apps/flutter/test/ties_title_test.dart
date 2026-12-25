import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/ties.dart';
import 'package:wordperch_playground/ui/cover_tint.dart';
import 'package:wordperch_playground/ui/stage/look.dart';
import 'package:wordperch_playground/ui/stage/ties_layout.dart';
import 'package:wordperch_playground/ui/tones.dart';

const _nodes = <TieNode>[
  (id: 'mara', name: 'Mara', detail: 'Mapmaker', line: 'I know this river.'),
  (id: 'jory', name: 'Jory', detail: 'Ferryman', line: ''),
];
const _links = <TieLink>[
  (from: 'mara', to: 'jory', label: 'asks', cause: false, imagined: false),
];

Map<String, String?> _fonts({required bool phone}) {
  final layout = TiesLayout(
    phone: phone,
    size: const Size(362, 700),
    scene: tieScene(_nodes, _links, 'mara'),
    nodes: _nodes,
    links: _links,
    open: 'mara',
    title: 'Who keeps the river',
    ring: false,
    look: StageLook.from(
      Tones.phoneDark,
      const CoverTint(Color(0xff224466), Color(0xff886622), false),
    ),
    scaler: TextScaler.noScaling,
  );
  return {
    for (final phrase in layout.phrases) phrase.words: phrase.style.fontFamily,
  };
}

void main() {
  test('on a phone the title of a card is in the app’s font', () {
    final fonts = _fonts(phone: true);
    expect(fonts['Who keeps the river'], 'Inter');
    expect(fonts['“I know this river.”'], 'Newsreader');
  });

  test('a larger screen keeps the title it had', () {
    expect(_fonts(phone: false)['Who keeps the river'], 'Newsreader');
  });
}
